import module java.base;
import java.util.List;

final String greeting = "Hello";
static int count;

void main() {
    var names = List.of("a", "b");
    for (var name : names) {
        IO.println(greeting + ", " + name);
    }
}

<T> T first(List<T> items) { return items.getFirst(); }

record Pair(String left, String right) {}
