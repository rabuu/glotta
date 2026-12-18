# Thoughts & Notes on Glotta

## General Pipeline
- source text
- (parsing)
- CST
- (abstraction)
- Cor
- {semantic analysis on Cor}
- (lowering)
- TACKY
- (codegen)
- Mach
- {fixup passes on Mach}
- (finalization)
- assembly
- (emission)
- NASM output text

## Syntax
- uniform function call syntax: a.foo(b) = foo(a, b)
- also for types: T.Ptr = Ptr(T)
- every intrinsic prefixed by # ?

## Type System
- different integer types: Int, Nat, Byte, Int32, Int64, Nat32, Nat64, ...
- Bool
- tuple types (), (T), (T, U), ...
- record types (x: T, y: S, ...)
- unit type as ()
- bottom type: Never (simple subtyping)
- ADTs (sum variants as distinct types?)
- pointer / reference types
- Str, Char, ...
- slice types
- type classes?

### How to do ADTs?
```
typ Person = (name: Str, age: Nat);
typ Animal =
  | Cat(name: Str)
  | Dog(name: Str, age: Nat)
  | Mouse;

let hp: Animal = Animal(Animal::Cat("Heinz-Peter"));
```
- every variant as it's own type?

## More Features
- pattern matching
- parametric polymorphism (monomorphization)
- meta-programming?
- overloading?

## Module System
- file <-> module
- nested modules (foo/foo.glo as module root?)
- everything is one compilation unit, circular dependencies allowed
- qualified identifiers
- visibility modifiers (@public)
- think about where modules are assembled
