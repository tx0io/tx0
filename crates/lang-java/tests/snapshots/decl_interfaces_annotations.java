@FunctionalInterface
public interface Visitor<R, E extends Exception> extends Base, Other<R> {
    int VERSION = 2;

    R visit(Node node) throws E;

    default R visitAll(List<? extends Node> nodes) throws E {
        return null;
    }

    static <T> Visitor<T, RuntimeException> empty() { return null; }

    private void helper() {}

    sealed interface Result permits Ok, Err {}
}

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD,})
@interface Config {
    String name() default "";
    int[] sizes() default {1, 2, 3};
    Class<?> type() default Object.class;
    Level level() default @Level(value = 1, tags = {"a", "b"});
    String[] empty() default {};
    long big() default 1L << 40;
}

@SuppressWarnings({"unchecked", "rawtypes"})
@a.b.Qualified(x = -1, y = Config.class, z = 'c' + 1)
class Annotated<@Ann T> {
    @Inject private @Nullable String name;
    java.util.@Ann List<@Ann String> list;
    String @Ann [] @Other [] matrix;

    <@Ann U> void method(@Ann final int x, String @Ann ... rest) {
        Object o = (@Ann String) name;
        Runnable r = @Ann Annotated::new;
    }
}
