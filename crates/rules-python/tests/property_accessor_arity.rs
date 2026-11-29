mod common;

use common::example;

#[test]
fn property_accessor_arity() {
    example(
        "property-accessor-arity",
        r#"
class Box:
    @property
    def size(self, unit):  # want "Python calls a property getter with the instance alone, which this one does not take"
        return unit

    @size.setter
    def size(self):  # want "Python calls a property setter with the instance and the value"
        pass

    @property
    def label(self):  # want "this property getter never returns a value, so the property is always `None`"
        self.text.strip()

    @property
    def area(self):
        return 1

    @property
    def broken(self):
        raise NotImplementedError

    @property
    def keys(self) -> NoReturn:
        self._fail()

    @property
    def stub(self):
        ...

    @area.setter
    def area(self, value):
        self._area = value

    @area.deleter
    def area(self):
        del self._area
"#,
    );
}
