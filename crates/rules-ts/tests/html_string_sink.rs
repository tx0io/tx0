mod common;

use common::example;

#[test]
fn html_string_sink() {
    example(
        "html-string-sink",
        r#"
function show(element: HTMLElement, message: string) {
  element.innerHTML = "<b>" + message + "</b>"; // want "this sets `innerHTML` from a computed string"
  element.innerHTML = "";
  element.insertAdjacentHTML("beforeend", message); // want "`insertAdjacentHTML` parses this computed string as HTML"
  document.write(message); // want "`write` parses this computed string as HTML"
  element.textContent = message;
}
"#,
    );
}
