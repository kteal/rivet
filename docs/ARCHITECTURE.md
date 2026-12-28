# How Rivet compiles a C program

Rivet compiles one C translation unit to RV32IM assembly. The driver in
[`main.rs`](../src/main.rs) calls four entry points. Follow the solid arrows
to see which data each stage passes to the next.

```mermaid
flowchart TD
    files["C file and included headers"] --> pp["preprocess_file"]
    pp -->|Tokens| parse["parse"]
    parse -->|Program| check["check"]
    check -->|TypedProgram| gen["generate"]
    gen --> asm["RV32IM assembly on stdout"]
    pp -.->|PreprocessFileError| diag["Driver diagnostics on stderr"]
    parse -.->|Diagnostic| diag
    check -.->|Diagnostic| diag
    gen -.->|Diagnostic| diag
```

The typed syntax tree is the last representation before assembly. Frame
layout happens inside code generation. The [runner](../scripts/run-rv32.sh)
uses external tools to assemble, link, and execute the program under QEMU.

## A program to trace

Save this example as `example.c`. It returns 42.

```c
unsigned short table[3] = { 6 * 7 };

int main(void) {
    int i = 1;
    return (i--, table[i]);
}
```

The compiler can compute the first array element before the program starts.
At runtime, the comma operator ensures that the decrement finishes before the
index is read. The final load must read exactly two bytes and zero-extend them.

From the repository root, inspect the assembly and then check the exit status
in the [development shell](../README.md#quick-start).

```sh
cargo run --quiet -- example.c
scripts/run-rv32.sh --expect 42 example.c
```

## Source files and tokens

[`preprocess_file`](../src/preprocess.rs) manages the root file and its
includes. For each file it splices escaped newlines, registers the resulting
text in a [`SourceMap`](../src/source.rs), and calls the
[lexer](../src/lexer.rs) with that file's `FileId`.

A token carries a kind and a `Span`. The span identifies a file and a range
of byte offsets within its spliced text. Keeping offsets on syntax nodes
lets the parser and semantic checker identify the offending operator or
identifier without calculating line and column numbers.

The driver lends its source map to preprocessing and keeps it even if
processing a header fails. All stages report [numbered diagnostics](DIAGNOSTICS.md)
with a kind and span. The driver uses the map to render the location.
An unreadable root file has no span, so `PreprocessFileError` also has an
I/O variant that carries the path and underlying error.

The preprocessor expands macros and selects active branches before parsing.
Its `#if` evaluator works on preprocessing tokens, where names such as
`defined` have special meaning. C constant evaluation happens later, once
expressions have types. A span alone cannot describe a chain of macro
expansions or recover physical lines removed by splicing.

## Parsing declarations and expressions

The [recursive-descent parser](../src/parser.rs) builds a
[`Program`](../src/ast.rs). It tracks ordinary names in nested scopes because
the meaning of `T *p;` depends on whether `T` currently names a typedef.
A local variable can hide a typedef from an outer scope.

### Declarations

At file scope the parser produces one `ExternalDecl` per declaration group
or function definition. A `DeclarationGroup` stores the shared base type,
storage class, and a list of declarators with optional initializers.
A standalone tag declaration has an empty list.

For `unsigned short table[3], *p;`, the parser preserves both declarator
trees. The checker resolves the base type once and applies each tree to it.

```mermaid
flowchart TD
    spec["unsigned short"] --> lower["Parser · lower_decl_spec"]
    lower --> parsed["ParsedType::UnsignedShort"]
    parsed --> resolve["Sema · resolve_type"]
    resolve --> base["Type::UnsignedShort"]
    base --> a["apply_declarator for table"]
    base --> p["apply_declarator for p"]
    arr["Array declarator, length 3"] --> a
    ptr["Pointer declarator"] --> p
    a --> at["Array of three unsigned shorts"]
    p --> pt["Pointer to unsigned short"]
```

For a function definition, the parser uses `function_params` to find the
parameter list and register parameter names before parsing the body.
The derived operator closest to the name determines whether the name
declares a function. For example, `int *f(int)` declares a function and
`int (*f)(int)` declares a pointer. Unnamed parameters use an `Abstract`
leaf in place of a name.

For built-in types, the parser records signedness, width, and base type
separately. This accepts different orders of valid specifiers and lets the
parser report a conflicting or repeated keyword at its own span.

### Expressions

Precedence comes from which parser calls which. At a left-associative
level, `parse_left_assoc` parses an operand, then repeatedly combines the
tree so far with the next operand. Each operator table maps token kinds to
`BinaryOp` variants at one precedence level.

The starting function matters because a comma can play two roles.

| Context | Starting function | What a top-level comma does |
| --- | --- | --- |
| Return expression, parenthesized expression, loop update | `parse_expr` | Combines two expressions |
| Call argument, scalar initializer, initializer list element | `parse_assignment` | Ends the current argument or initializer |
| Enumerator value, case label | `parse_conditional` | Ends the value or causes a syntax error in the surrounding construct |

For example, `f(i, table[i])` has two arguments. In
`f((i, table[i]))`, the inner parentheses restart at `parse_expr`, so
the call has one argument. The comma expression discards the value of
`i` and passes the array element to `f`.

Assignment recurses on the right. The conditional operator parses its middle
operand as a full expression and its last operand as another conditional.
That makes `a ? b : c ? d : e` group as `a ? b : (c ? d : e)`.

## Semantic analysis and the typed tree

The [semantic checker](../src/sema.rs) resolves names, checks operations, and
builds a [`TypedProgram`](../src/typed_ast.rs). Local scopes and file-scope
symbols distinguish shadowed objects. Each scope has a tag table shared by
structs and enums, separate from ordinary names. The checker also tracks the
current return type, loop depth, and enclosing switches to validate statements
in context.

Object references carry a `LocalId` or `GlobalId`. In the example, both uses
of `i` refer to the same local slot. Code generation can find the slot by ID
even when another block declares a different variable named `i`.

### File-scope declarations

The first pass registers symbols and resolves linkage. A single group can
contain both objects and function prototypes. The checker classifies each
declarator by its resolved type, so a function typedef works too. Parameter
adjustment turns an array into a pointer to its element and a function into
a pointer to that function. For `int m[2][3]`, the element is a row of
three integers.

Each global object receives a `GlobalId` that indexes the checker's vector of
global symbols. The first pass merges declarations of the same object under
that ID. The second pass checks function bodies and evaluates explicit
initializers. Finalization produces one `TypedGlobalDecl` per object in order
of first declaration.

For example, `int x; extern int x; int x = 42;` produces one initialized
definition. A tentative definition such as `int y;` becomes zero-initialized
if no explicit definition appears. A declaration alone, such as
`extern int z;`, gives codegen a name for references but emits no storage.

### When an expression needs an address

`check_expr_raw` preserves the expression's original form. `check_expr` then
applies the conversions required in a value context. The typed tree records
these conversions with `ArrayToPointer`, `FunctionToPointer`, and
`LvalueToRvalue` nodes.

```mermaid
flowchart TD
    obj["table is an array object"] --> context{"How is table used?"}
    context -->|Indexing| decay["ArrayToPointer"]
    decay --> index["Compute address of element i"]
    index --> load["LvalueToRvalue loads the element"]
    context -->|Address of| addr["Pointer to the whole array"]
    context -->|Sizeof| size["Size of the whole array in bytes"]
```

In the example, `table[i]` needs an element value. In `&table`, the array
retains its full type, giving a pointer to an array of three elements.
`sizeof table` yields 6. An array is addressable, but assigning to the whole
array is invalid. The checker has separate paths for these two questions.

## Types, layout, and conversions

[`types.rs`](../src/types.rs) defines the target's type rules.
A `Type::Struct` or `Type::Enum` holds a `StructId` or `EnumId`. The checker
stores definitions in a `TypeTable` and passes it to code generation with
the `TypedProgram`. Completing a forward-declared struct keeps its ID.

`TypeTable::size`, `TypeTable::align`, and `TypeTable::field_info` supply the layout facts
used for array indexing, struct members, global storage, and stack slots.
Struct layout aligns each field and rounds the final size up to the largest
field alignment so consecutive array elements stay aligned.

`IntegerProperties` records width, signedness, and `IntegerRank`. Rank and
width answer different questions. On RV32, `int` and `long` both occupy
four bytes, but `long` has higher rank.

- `Type::promoted` promotes Boolean, character, short and enum types to
  `int` on this target.
- `Type::usual_arithmetic_type` promotes both operands before selecting a
  common type using rank, signedness, and representable range.
- `IntegerProperties::convert_value` keeps the destination's low bits and
  interprets them according to its signedness. Conversion to `bool` tests
  the entire value for zero, so even 256 becomes 1.

`check_binary_op_types` distinguishes the type used to perform an operation
from the type of its result. For `unsigned int x` and `int y`, the comparison
`x < y` uses unsigned ordering and produces an `int`. Code generation uses
`operand_ty` to choose the comparison instruction. The enclosing expression
sees the result type in `TypedExpr.ty`.

Comma has no common arithmetic type. Both operands are checked independently.
The right operand supplies the result type, so the example's comma expression
has type `unsigned short` before conversion for the return.

## Constant evaluation and initialization

The [integer constant evaluator](../src/const_eval.rs) operates on typed
expressions. Semantic analysis invokes it for array bounds, enumerators,
case labels and global integer initializers. Null pointer constant checks also use it to
recognize integer expressions that evaluate to zero.

```mermaid
flowchart TD
    init["Initializer syntax"] --> check["check_initializer"]
    check --> typed["TypedInitializer"]
    typed -->|Local| runtime["Emit expressions at runtime"]
    typed -->|Global| eval["Evaluate each constant in sema"]
    eval -->|Success| values["GlobalInitializer with integer values"]
    eval -->|Failure| err["Diagnostic at the failing span"]
    values --> data["Convert to destination width and emit data"]
```

The evaluator uses `i64` to hold both signed and unsigned RV32 values.
Expression types determine the arithmetic rules. For example, unsigned
multiplication wraps at 32 bits and signed multiplication checks overflow.
Integer casts use the destination's integer properties.

Type checking visits both branches of a conditional. Evaluation visits only
the selected branch. An evaluated comma operator produces `NotConstant`
before either operand is evaluated, so `(1, 2)` fails as an enumerator
value while `1 ? 42 : (1, 2)` succeeds.

For the example, `check_global_decl` stores `GlobalInitializer::List` with
one value, 42. Code generation converts that value to the element type,
aligns the array, and reserves four zero bytes for the remaining elements.

```asm
.balign 2
table:
    .half 42
    .zero 4
```

## RV32IM code generation

[`codegen.rs`](../src/codegen.rs) walks the typed tree. `emit_addr` computes
an address in `a0`. `emit_expr` leaves a scalar result in `a0`. Keeping these
operations separate lets reads, writes, and address-of share the calculation
of an object's location.

### Frames and calls

`FrameLayout::for_function` assigns aligned slots to parameters and local
declarations before emitting the body. It reserves eight bytes for the return
address and previous frame pointer, then rounds the frame size up to a
multiple of 16. The example needs one 16-byte frame.

| Offset from `s0` | Contents in `main` |
| --- | --- |
| −4 | Saved return address |
| −8 | Previous frame pointer |
| −12 | Local `i` |
| −16 | Padding |

Each temporary push reserves 16 bytes to keep `sp` aligned, while `s0` keeps
local offsets stable. For a call,
Rivet evaluates arguments into temporary stack storage, then pops them in
reverse order into the corresponding registers `a0` through `a7`. The callee
copies its parameters into frame slots. Supporting more arguments will
require caller and callee to agree on stack argument locations.

### Following the return expression

An ordinary arithmetic operation saves the left result while evaluating the
right, restores the left into `t0`, and combines the registers. Comma can
discard the left result immediately. Logical AND and OR can skip the right
operand entirely. These cases take separate paths through `emit_binary`.

The example ends with `return (i--, table[i]);`.

1. Store the decremented value, zero, in the slot for `i`. The old value
   produced by postfix decrement is discarded by the comma operator.
2. Load the address of `table`. Read `i` and shift the index left by one
   because each element occupies two bytes. Add the offset to the base.
3. Load the element with `lhu`, which zero-extends it into `a0`. The
   epilogue restores the saved registers and returns with 42 in `a0`.

## Tests

For focused examples, see the [parser](../tests/parser.rs),
[semantic](../tests/sema.rs), and [type](../tests/types.rs) tests.
[Assembly tests](../tests/codegen.rs) inspect emitted instructions, while
[QEMU tests](../tests/qemu.rs) check the behavior of compiled programs.
