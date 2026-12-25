# Riff 0.1 language

A program contains function declarations and exactly one `task main { ... }`. Functions are declared with `fn name(parameter: type) -> type { ... }`. Omit the return type for void functions.

Types are `int` (signed 64-bit), `bool`, `str` and `void`. Strings are immutable UTF-8 literals or borrowed environment values. Escapes: newline, carriage return, tab, backslash and double quote.

Declare with `name := expression`; update with `name = expression`. A variable keeps its initial type. Inner scopes may shadow outer names. Function parameters cannot be void. Names are case-sensitive.

Statements: declarations, assignments, function calls, `say expression`, `guard condition`, `return expression`, `if condition { ... } else { ... }`, and `while condition { ... }`. Optional semicolons separate statements. Comments begin with `//`.

Operator precedence, low to high: `||`, `&&`, equality, ordering, addition/subtraction, multiplication/division/remainder, unary negation/not. Logical operators short-circuit. String equality compares contents. Integer overflow, division by zero and invalid remainder terminate with a runtime diagnostic.

Functions must be declared before use; self-recursion is supported. A non-void function must finish with an explicit top-level return, even if branches already return. There is no implicit numeric/boolean conversion.

Native expression evaluation follows C's unspecified argument evaluation order. Avoid multiple side-effecting calls within one expression; assign their results to separate variables in the desired order. This limitation will be removed by lowering expressions into ordered temporary values.

The source is checked before code generation. The C compiler and platform runtime remain trusted components. Riff 0.1 does not prove memory safety or functional correctness.
