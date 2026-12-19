# Contributing

## Documentation
* Requirements must not include implementation details.
* Behaviour scenarios should be concrete and testable.

## Style
* Prefer a functional style.
* Prefer guard clauses over nested ifs.
* Begin function names with verbs, except for tests and trait methods.
* Prefer expect over unwrap to document the invariant.
* Use Rust edition 2024. Do not use mod.rs.

## JS
* Do not use semicolons.
* Do not use ternary operators. Use guard clauses.
* Use modern JavaScript: ES2026+ and ES modules.

## Template
* Use only colors from the defined palette.
* Use BEM names: block, element, and modifier.
* Use `span` and `div` for BEM elements. Use other elements only when necessary.
* Do not use ARIA, role, or other optional attributes.
* Avoid redundant wrappers.
 
## Tests
* Only feature tests are allowed.
* Each feature test corresponds to one scenario from documentation, and each scenario corresponds to one feature test.
* Name every feature test after its user scenario in snake case, omitting articles. `A user creates a chain` becomes `user_creates_chain`.
