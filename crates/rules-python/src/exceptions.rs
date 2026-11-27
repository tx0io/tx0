//! The hierarchy of Python's builtin exceptions, as of Python 3.14.

/// The base class of a builtin exception, or `None` for `BaseException` and for names that
/// are not builtin exceptions. The aliases `IOError` and `EnvironmentError` are `OSError`.
pub(crate) fn base(name: &str) -> Option<&'static str> {
    Some(match name {
        "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" | "Exception" | "BaseExceptionGroup" => {
            "BaseException"
        }
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError" | "ReferenceError"
        | "RuntimeError" | "StopAsyncIteration" | "StopIteration" | "SyntaxError" | "SystemError"
        | "TypeError" | "ValueError" | "Warning" => "Exception",
        "ExceptionGroup" => "BaseExceptionGroup",
        "FloatingPointError" | "OverflowError" | "ZeroDivisionError" => "ArithmeticError",
        "ModuleNotFoundError" => "ImportError",
        "IndexError" | "KeyError" => "LookupError",
        "UnboundLocalError" => "NameError",
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => "OSError",
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => {
            "ConnectionError"
        }
        "NotImplementedError" | "RecursionError" | "PythonFinalizationError" => "RuntimeError",
        "IndentationError" => "SyntaxError",
        "TabError" => "IndentationError",
        "UnicodeError" => "ValueError",
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => "UnicodeError",
        "DeprecationWarning"
        | "PendingDeprecationWarning"
        | "RuntimeWarning"
        | "SyntaxWarning"
        | "UserWarning"
        | "FutureWarning"
        | "ImportWarning"
        | "UnicodeWarning"
        | "BytesWarning"
        | "ResourceWarning"
        | "EncodingWarning" => "Warning",
        _ => return None,
    })
}

/// The name of a builtin exception with its aliases resolved.
pub(crate) fn canonical(name: &str) -> &str {
    match name {
        "IOError" | "EnvironmentError" => "OSError",
        _ => name,
    }
}

/// Whether a name is a builtin exception class.
pub(crate) fn is_builtin_exception(name: &str) -> bool {
    let name = canonical(name);
    name == "BaseException" || base(name).is_some()
}

/// Whether the builtin exception `sub` is `sup` or derives from it.
pub(crate) fn derives(sub: &str, sup: &str) -> bool {
    let sup = canonical(sup);
    let mut at = Some(canonical(sub));
    while let Some(name) = at {
        if name == sup {
            return true;
        }
        at = base(name);
    }
    false
}
