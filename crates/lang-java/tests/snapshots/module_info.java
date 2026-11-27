import java.util.spi.ToolProvider;

/** The module. */
@Deprecated
open module com.example.app {
    requires java.base;
    requires transitive java.sql;
    requires static java.compiler;
    requires static transitive org.slf4j;
    requires transitive;
    exports com.example.api;
    exports com.example.internal to com.example.test, com.example.tools;
    opens com.example.model;
    opens com.example.impl to java.persistence;
    uses com.example.spi.Plugin;
    provides ToolProvider with com.example.Tool, com.example.OtherTool;
}
