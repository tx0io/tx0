class Lexical {
    String unclosed = "abc;
    char empty = '';
    char wide = 'ab';
    int octal = 09;
    int underscore = 1_;
    long big = 99999999999999999999L;
    double huge = 1e999;
    String escape = "\q";
    String unicode = "\u00G0";
    String block = """no newline""";
    /* unclosed comment
}
