use tx0_rule::Context;

use crate::syntax::{calls, provided_functions};

rule! {
    /// `str_replace('a', 'b')`, `array_key_exists($key)` or `strlen($a, $b)`: since PHP 8 a
    /// call of a built-in function with too few or too many arguments throws an
    /// `ArgumentCountError` every time it runs. Usually an argument was forgotten, or a
    /// parenthesis closes in the wrong place.
    ///
    /// Reported is a call of a common built-in function by its plain name with a number of
    /// arguments outside what the function takes. Calls with named or spread arguments, and
    /// functions that the file declares itself, are left alone.
    BuiltinArgumentCount,
    "builtin-argument-count",
    Strict,
    Error,
    ["bug"],
    "a built-in function is called with too few or too many arguments, which PHP 8 rejects",
}

/// Built-in functions with the fewest and the most arguments they take, `None` for no limit.
const ARITY: &[(&str, usize, Option<usize>)] = &[
    ("abs", 1, Some(1)),
    ("addslashes", 1, Some(1)),
    ("array_chunk", 2, Some(3)),
    ("array_column", 2, Some(3)),
    ("array_combine", 2, Some(2)),
    ("array_count_values", 1, Some(1)),
    ("array_diff", 1, None),
    ("array_fill", 3, Some(3)),
    ("array_fill_keys", 2, Some(2)),
    ("array_filter", 1, Some(3)),
    ("array_flip", 1, Some(1)),
    ("array_intersect", 1, None),
    ("array_key_exists", 2, Some(2)),
    ("array_key_first", 1, Some(1)),
    ("array_key_last", 1, Some(1)),
    ("array_keys", 1, Some(3)),
    ("array_map", 2, None),
    ("array_pad", 3, Some(3)),
    ("array_pop", 1, Some(1)),
    ("array_product", 1, Some(1)),
    ("array_push", 1, None),
    ("array_rand", 1, Some(2)),
    ("array_reduce", 2, Some(3)),
    ("array_reverse", 1, Some(2)),
    ("array_search", 2, Some(3)),
    ("array_shift", 1, Some(1)),
    ("array_slice", 2, Some(4)),
    ("array_splice", 2, Some(4)),
    ("array_sum", 1, Some(1)),
    ("array_unique", 1, Some(2)),
    ("array_unshift", 1, None),
    ("array_values", 1, Some(1)),
    ("array_walk", 2, Some(3)),
    ("arsort", 1, Some(2)),
    ("asort", 1, Some(2)),
    ("base64_decode", 1, Some(2)),
    ("base64_encode", 1, Some(1)),
    ("basename", 1, Some(2)),
    ("bin2hex", 1, Some(1)),
    ("call_user_func", 1, None),
    ("call_user_func_array", 2, Some(2)),
    ("ceil", 1, Some(1)),
    ("chr", 1, Some(1)),
    ("class_exists", 1, Some(2)),
    ("compact", 1, None),
    ("count", 1, Some(2)),
    ("crc32", 1, Some(1)),
    ("dirname", 1, Some(2)),
    ("explode", 2, Some(3)),
    ("fclose", 1, Some(1)),
    ("feof", 1, Some(1)),
    ("file_exists", 1, Some(1)),
    ("file_put_contents", 2, Some(4)),
    ("floatval", 1, Some(1)),
    ("floor", 1, Some(1)),
    ("fopen", 2, Some(4)),
    ("fread", 2, Some(2)),
    ("function_exists", 1, Some(1)),
    ("fwrite", 2, Some(3)),
    ("gettype", 1, Some(1)),
    ("hash_hmac", 3, Some(4)),
    ("hex2bin", 1, Some(1)),
    ("hexdec", 1, Some(1)),
    ("htmlspecialchars", 1, Some(4)),
    ("implode", 1, Some(2)),
    ("in_array", 2, Some(3)),
    ("intval", 1, Some(2)),
    ("is_array", 1, Some(1)),
    ("is_bool", 1, Some(1)),
    ("is_dir", 1, Some(1)),
    ("is_file", 1, Some(1)),
    ("is_float", 1, Some(1)),
    ("is_int", 1, Some(1)),
    ("is_null", 1, Some(1)),
    ("is_numeric", 1, Some(1)),
    ("is_object", 1, Some(1)),
    ("is_string", 1, Some(1)),
    ("json_decode", 1, Some(4)),
    ("json_encode", 1, Some(3)),
    ("krsort", 1, Some(2)),
    ("ksort", 1, Some(2)),
    ("lcfirst", 1, Some(1)),
    ("ltrim", 1, Some(2)),
    ("max", 1, None),
    ("md5", 1, Some(2)),
    ("method_exists", 2, Some(2)),
    ("min", 1, None),
    ("nl2br", 1, Some(2)),
    ("ord", 1, Some(1)),
    ("password_verify", 2, Some(2)),
    ("pathinfo", 1, Some(2)),
    ("preg_match", 2, Some(5)),
    ("preg_match_all", 2, Some(5)),
    ("preg_quote", 1, Some(2)),
    ("preg_replace", 3, Some(5)),
    ("preg_replace_callback", 3, Some(6)),
    ("preg_split", 2, Some(4)),
    ("property_exists", 2, Some(2)),
    ("random_bytes", 1, Some(1)),
    ("random_int", 2, Some(2)),
    ("range", 2, Some(3)),
    ("rawurlencode", 1, Some(1)),
    ("rsort", 1, Some(2)),
    ("rtrim", 1, Some(2)),
    ("serialize", 1, Some(1)),
    ("sha1", 1, Some(2)),
    ("shuffle", 1, Some(1)),
    ("sort", 1, Some(2)),
    ("sprintf", 1, None),
    ("str_contains", 2, Some(2)),
    ("str_ends_with", 2, Some(2)),
    ("str_ireplace", 3, Some(4)),
    ("str_pad", 2, Some(4)),
    ("str_repeat", 2, Some(2)),
    ("str_replace", 3, Some(4)),
    ("str_split", 1, Some(2)),
    ("str_starts_with", 2, Some(2)),
    ("strcasecmp", 2, Some(2)),
    ("strcmp", 2, Some(2)),
    ("stripos", 2, Some(3)),
    ("stripslashes", 1, Some(1)),
    ("strlen", 1, Some(1)),
    ("strncasecmp", 3, Some(3)),
    ("strncmp", 3, Some(3)),
    ("strpos", 2, Some(3)),
    ("strrev", 1, Some(1)),
    ("strrpos", 2, Some(3)),
    ("strstr", 2, Some(3)),
    ("strtolower", 1, Some(1)),
    ("strtoupper", 1, Some(1)),
    ("strval", 1, Some(1)),
    ("substr", 2, Some(3)),
    ("substr_count", 2, Some(4)),
    ("substr_replace", 3, Some(4)),
    ("trim", 1, Some(2)),
    ("uasort", 2, Some(2)),
    ("ucfirst", 1, Some(1)),
    ("uksort", 2, Some(2)),
    ("unserialize", 1, Some(2)),
    ("urldecode", 1, Some(1)),
    ("urlencode", 1, Some(1)),
    ("usort", 2, Some(2)),
    ("vsprintf", 2, Some(2)),
];

/// What a number of arguments is said as.
fn arguments(n: usize) -> String {
    if n == 1 { "1 argument".to_owned() } else { format!("{n} arguments") }
}

fn check(cx: &mut Context<'_>) {
    let mut provided: Option<Vec<String>> = None;
    let mut found = Vec::new();
    for call in calls(cx) {
        let Ok(at) = ARITY.binary_search_by(|(name, ..)| (*name).cmp(call.name())) else { continue };
        if call.has_unusual_args() {
            continue;
        }
        let (name, min, max) = ARITY[at];
        let n = call.arg_count();
        let expected = match max {
            _ if n >= min && max.is_none_or(|max| n <= max) => continue,
            Some(max) if max == min => arguments(max),
            _ if n < min => format!("at least {}", arguments(min)),
            Some(max) => format!("at most {}", arguments(max)),
            None => continue,
        };
        if provided.get_or_insert_with(|| provided_functions(cx)).iter().any(|p| p == name) {
            continue;
        }
        found.push((call.node, name, n, expected));
    }
    for (node, name, n, expected) in found {
        cx.report(node, format!("`{name}` takes {expected}, but is given {n}"))
            .note("PHP 8 throws an ArgumentCountError for this call")
            .emit();
    }
}

#[cfg(test)]
mod tests {
    use super::ARITY;

    #[test]
    fn the_table_is_sorted() {
        assert!(ARITY.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(ARITY.iter().all(|(_, min, max)| max.is_none_or(|max| max >= *min)));
    }
}
