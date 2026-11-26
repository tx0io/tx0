class Empty: pass

class Child(Base, metaclass=Meta, **options):
    """Docstring."""

    attr: int = 0

    def method(self):
        return self.attr

    @property
    def value(self): return 1

    class Nested:
        pass

class Generic[T](list[T]): ...
class Star(*bases): pass
class Parens(): pass
