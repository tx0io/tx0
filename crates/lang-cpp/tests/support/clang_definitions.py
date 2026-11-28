"""Clang as a reference for the C++ parser's tests: lists the functions and classes that
clang sees defined in each file named on standard input, one path per line.

For each file it prints a line `file<TAB>path<TAB>errors` with the number of errors clang
reported, then one line per definition in the file itself:
`def<TAB>kind<TAB>line<TAB>name`, where kind is `function` or `class` and line is where
the name is written, or for a definition made by a macro, where the macro is used.

It talks to libclang through ctypes, so that it needs nothing beyond Python and the
library, which the first argument names. The remaining arguments go to clang.
"""

import ctypes
import sys


class Cursor(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_int), ("xdata", ctypes.c_int), ("data", ctypes.c_void_p * 3)]


class Location(ctypes.Structure):
    _fields_ = [("ptr_data", ctypes.c_void_p * 2), ("int_data", ctypes.c_uint)]


class String(ctypes.Structure):
    _fields_ = [("data", ctypes.c_void_p), ("private_flags", ctypes.c_uint)]


FUNCTIONS = {8, 21, 24, 25, 26, 30}  # function, method, constructor, destructor, conversion, template
CLASSES = {2, 3, 4, 31, 32}  # struct, union, class, class template, partial specialization
CONTAINERS = {2, 3, 4, 22, 23, 31, 32, 30, 300, 301}  # classes, namespace, linkage, templates
NAMESPACE, LINKAGE = 22, 23
EXPORT = 304


def main():
    lib = ctypes.CDLL(sys.argv[1])
    args = [a.encode() for a in sys.argv[2:]]
    lib.clang_createIndex.restype = ctypes.c_void_p
    lib.clang_parseTranslationUnit.restype = ctypes.c_void_p
    lib.clang_parseTranslationUnit.argtypes = [
        ctypes.c_void_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_char_p), ctypes.c_int,
        ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint,
    ]
    lib.clang_getTranslationUnitCursor.restype = Cursor
    lib.clang_getTranslationUnitCursor.argtypes = [ctypes.c_void_p]
    lib.clang_getCursorLocation.restype = Location
    lib.clang_getCursorLocation.argtypes = [Cursor]
    lib.clang_Location_isFromMainFile.argtypes = [Location]
    lib.clang_getExpansionLocation.argtypes = [
        Location, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint), ctypes.POINTER(ctypes.c_uint),
        ctypes.POINTER(ctypes.c_uint),
    ]
    lib.clang_isCursorDefinition.argtypes = [Cursor]
    lib.clang_getCursorSpelling.restype = String
    lib.clang_getCursorSpelling.argtypes = [Cursor]
    lib.clang_getCString.restype = ctypes.c_char_p
    lib.clang_getCString.argtypes = [String]
    lib.clang_disposeString.argtypes = [String]
    lib.clang_getNumDiagnostics.argtypes = [ctypes.c_void_p]
    lib.clang_getDiagnostic.restype = ctypes.c_void_p
    lib.clang_getDiagnostic.argtypes = [ctypes.c_void_p, ctypes.c_uint]
    lib.clang_getDiagnosticSeverity.argtypes = [ctypes.c_void_p]
    lib.clang_disposeDiagnostic.argtypes = [ctypes.c_void_p]
    lib.clang_disposeTranslationUnit.argtypes = [ctypes.c_void_p]
    visitor_type = ctypes.CFUNCTYPE(ctypes.c_int, Cursor, Cursor, ctypes.c_void_p)
    lib.clang_visitChildren.argtypes = [Cursor, visitor_type, ctypes.c_void_p]

    index = lib.clang_createIndex(0, 0)
    argv = (ctypes.c_char_p * len(args))(*args)
    # Incomplete, and keep going after fatal errors.
    options = 0x02 | 0x10000
    out = sys.stdout
    for path in sys.stdin.read().splitlines():
        unit = lib.clang_parseTranslationUnit(index, path.encode(), argv, len(args), None, 0, options)
        if not unit:
            out.write(f"file\t{path}\t-1\n")
            continue
        errors = 0
        for i in range(lib.clang_getNumDiagnostics(unit)):
            diagnostic = lib.clang_getDiagnostic(unit, i)
            if lib.clang_getDiagnosticSeverity(diagnostic) >= 3:
                errors += 1
            lib.clang_disposeDiagnostic(diagnostic)
        out.write(f"file\t{path}\t{errors}\n")
        seen = set()

        def visit(cursor, _parent, _data):
            kind = cursor.kind
            location = lib.clang_getCursorLocation(cursor)
            if not lib.clang_Location_isFromMainFile(location):
                return 1
            if kind in FUNCTIONS or kind in CLASSES:
                if lib.clang_isCursorDefinition(cursor):
                    line = ctypes.c_uint()
                    lib.clang_getExpansionLocation(location, None, ctypes.byref(line), None, None)
                    spelling = lib.clang_getCursorSpelling(cursor)
                    name = (lib.clang_getCString(spelling) or b"").decode(errors="replace")
                    lib.clang_disposeString(spelling)
                    what = "function" if kind in FUNCTIONS else "class"
                    key = (what, line.value, name)
                    if key not in seen:
                        seen.add(key)
                        out.write(f"def\t{what}\t{line.value}\t{name}\n")
            if kind in CONTAINERS or kind in (NAMESPACE, LINKAGE, EXPORT):
                return 2
            return 1

        lib.clang_visitChildren(lib.clang_getTranslationUnitCursor(unit), visitor_type(visit), None)
        lib.clang_disposeTranslationUnit(unit)
        out.flush()


main()
