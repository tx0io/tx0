mod common;

use common::example_tsx;

#[test]
fn img_without_alt() {
    example_tsx(
        "img-without-alt",
        r#"
export const Logo = () => <img src="/logo.png" />; // want "this `<img>` has no `alt` text"
export const Decor = () => <img src="/line.png" alt="" />;
export const Named = () => <img src="/me.png" aria-label="Me" />;
export const Spread = (p: object) => <img {...p} />;
export const Button = () => <input type="image" src="/go.png" />; // want "this `<input>` has no `alt` text"
"#,
    );
}

#[test]
fn hover_handler_without_focus() {
    example_tsx(
        "hover-handler-without-focus",
        r#"
export const Tip = ({ show }: { show: () => void }) => (
  <span onMouseOver={show}>?</span> // want "`onMouseOver` has no `onFocus` counterpart"
);
export const Both = ({ show, hide }: { show: () => void; hide: () => void }) => (
  <span onMouseOver={show} onFocus={show} onMouseOut={hide} onBlur={hide}>?</span>
);
"#,
    );
}

#[test]
fn click_without_key_handler() {
    example_tsx(
        "click-without-key-handler",
        r#"
export const Card = ({ open }: { open: () => void }) => (
  <div onClick={open}>Open</div> // want "this `<div>` handles clicks but no key events"
);
export const Keys = ({ open }: { open: () => void }) => (
  <div onClick={open} onKeyDown={open} role="button" tabIndex={0}>Open</div>
);
export const Real = ({ open }: { open: () => void }) => <button onClick={open}>Open</button>;
"#,
    );
}

#[test]
fn untitled_iframe() {
    example_tsx(
        "untitled-iframe",
        r#"
export const Map = () => <iframe src="https://maps.example.com" />; // want "this `<iframe>` has no title"
export const Video = () => <iframe src="/v" title="Product video" />;
"#,
    );
}

#[test]
fn empty_link() {
    example_tsx(
        "empty-link",
        r#"
export const Home = () => <a href="/" />; // want "this link has no content"
export const Text = () => <a href="/">Home</a>;
export const Label = () => <a href="/" aria-label="Home" />;
"#,
    );
}

#[test]
fn empty_heading() {
    example_tsx(
        "empty-heading",
        r#"
export const Title = () => <h1 className="title"></h1>; // want "this `<h1>` has no content"
export const Named = ({ name }: { name: string }) => <h2>{name}</h2>;
"#,
    );
}

#[test]
fn alt_text_says_image() {
    example_tsx(
        "alt-text-says-image",
        r#"
export const Me = () => <img src="/me.jpg" alt="Photo of me" />; // want "this `alt` text says"
export const Team = () => <img src="/team.jpg" alt="The team at the 2024 offsite" />;
"#,
    );
}

#[test]
fn positive_tab_index() {
    example_tsx(
        "positive-tab-index",
        r#"
export const First = () => <input tabIndex={3} />; // want "this `tabIndex` above 0"
export const Normal = () => <div tabIndex={0} role="button">x</div>;
export const Script = () => <div tabIndex="-1">x</div>;
"#,
    );
}

#[test]
fn access_key_attribute() {
    example_tsx(
        "access-key-attribute",
        r#"
export const Save = () => <button accessKey="s">Save</button>; // want "`accessKey` defines a shortcut"
export const None = () => <button accessKey="">Save</button>;
"#,
    );
}

#[test]
fn focus_taken_on_load() {
    example_tsx(
        "focus-taken-on-load",
        r#"
export const Search = () => <input autoFocus />; // want "this element takes focus on its own"
export const Off = () => <input autoFocus={false} />;
"#,
    );
}

#[test]
fn hidden_focusable_element() {
    example_tsx(
        "hidden-focusable-element",
        r#"
export const Close = () => <button aria-hidden="true">x</button>; // want "this `<button>` is hidden from assistive technology"
export const Icon = () => <span aria-hidden="true">*</span>;
export const Off = () => <a href="/" aria-hidden tabIndex={-1}>x</a>;
"#,
    );
}

#[test]
fn role_value_not_in_aria() {
    example_tsx(
        "role-value-not-in-aria",
        r#"
export const A = () => <div role="buton">x</div>; // want "`buton` is not a role that WAI-ARIA defines"
export const B = () => <div role="widget">x</div>; // want "`widget` is an abstract role"
export const C = () => <div role="button" tabIndex={0}>x</div>;
export const D = () => <section role="doc-chapter">x</section>;
"#,
    );
}

#[test]
fn aria_value_mismatch() {
    example_tsx(
        "aria-value-mismatch",
        r#"
export const A = () => <div aria-hidden="yes">x</div>; // want "`aria-hidden` does not accept the value"
export const B = () => <div aria-level="two" role="heading">x</div>; // want "`aria-level` does not accept"
export const C = () => <div aria-hidden="true" aria-live="polite">x</div>;
export const D = ({ open }: { open: boolean }) => <button aria-expanded={open}>x</button>;
"#,
    );
}

#[test]
fn unknown_aria_attribute() {
    example_tsx(
        "unknown-aria-attribute",
        r#"
export const A = () => <input aria-labeledby="name" />; // want "`aria-labeledby` is not an ARIA state or property"
export const B = () => <input aria-labelledby="name" />;
"#,
    );
}

#[test]
fn role_repeats_implicit() {
    example_tsx(
        "role-repeats-implicit",
        r#"
export const A = () => <button role="button">Go</button>; // want "`<button>` has the role `button` already"
export const B = () => <nav role="navigation">x</nav>; // want "`<nav>` has the role `navigation` already"
export const C = () => <ul role="list"><li>x</li></ul>;
"#,
    );
}

#[test]
fn role_instead_of_element() {
    example_tsx(
        "role-instead-of-element",
        r#"
export const A = ({ go }: { go: () => void }) => <div role="button" onClick={go}>Go</div>; // want "the role `button` is what `<button>` provides natively"
export const B = () => <div role="tabpanel">x</div>;
"#,
    );
}

#[test]
fn aria_on_hidden_element() {
    example_tsx(
        "aria-on-hidden-element",
        r#"
export const A = () => <meta charSet="utf-8" aria-hidden="true" />; // want "`aria-hidden` has no effect on `<meta>`"
export const B = () => <div aria-hidden="true" />;
"#,
    );
}

#[test]
fn role_missing_required_state() {
    example_tsx(
        "role-missing-required-state",
        r#"
export const A = ({ on }: { on: () => void }) => <span role="checkbox" tabIndex={0} onClick={on}>x</span>; // want "the role `checkbox` needs `aria-checked`"
export const B = ({ c }: { c: boolean }) => <span role="checkbox" aria-checked={c} tabIndex={0}>x</span>;
export const C = () => <input type="checkbox" role="switch" />;
"#,
    );
}

#[test]
fn active_descendant_not_focusable() {
    example_tsx(
        "active-descendant-not-focusable",
        r#"
export const A = ({ id }: { id: string }) => <div role="listbox" aria-activedescendant={id}>x</div>; // want "uses `aria-activedescendant` but cannot take focus"
export const B = ({ id }: { id: string }) => <div role="listbox" tabIndex={0} aria-activedescendant={id}>x</div>;
"#,
    );
}

#[test]
fn interactive_role_not_focusable() {
    example_tsx(
        "interactive-role-not-focusable",
        r#"
export const A = ({ go }: { go: () => void }) => <div role="button" onClick={go}>Go</div>; // want "this `button` reacts to input but the keyboard cannot reach it"
export const B = ({ go }: { go: () => void }) => <div role="button" tabIndex={0} onClick={go} onKeyDown={go}>Go</div>;
"#,
    );
}

#[test]
fn interactive_role_on_content_element() {
    example_tsx(
        "interactive-role-on-content-element",
        r#"
export const A = ({ go }: { go: () => void }) => <h2 role="button" onClick={go}>More</h2>; // want "`<h2>` is content, but the role `button`"
export const B = () => <ul role="listbox"><li role="option">x</li></ul>;
"#,
    );
}

#[test]
fn content_role_on_control() {
    example_tsx(
        "content-role-on-control",
        r#"
export const A = () => <button role="heading">Title</button>; // want "`<button>` is a control, but the role `heading`"
export const B = () => <button role="tab">Title</button>;
"#,
    );
}

#[test]
fn link_used_as_button() {
    example_tsx(
        "link-used-as-button",
        r##"
export const A = ({ go }: { go: () => void }) => <a onClick={go}>Go</a>; // want "this link has no `href` and acts as a button"
export const B = ({ go }: { go: () => void }) => <a href="#" onClick={go}>Go</a>; // want "this link leads nowhere"
export const C = ({ go }: { go: () => void }) => <a href="/next" onClick={go}>Go</a>;
"##,
    );
}

#[test]
fn focusable_content_element() {
    example_tsx(
        "focusable-content-element",
        r#"
export const A = () => <article tabIndex={0}>x</article>; // want "this `<article>` is not a control"
export const B = () => <div role="button" tabIndex={0}>x</div>;
"#,
    );
}

#[test]
fn handler_on_content_element() {
    example_tsx(
        "handler-on-content-element",
        r#"
export const A = ({ go }: { go: () => void }) => <li onClick={go}>x</li>; // want "`<li>` is content, but this handler"
export const B = ({ go }: { go: () => void }) => <li role="option" onClick={go}>x</li>;
"#,
    );
}

#[test]
fn handler_on_generic_element() {
    example_tsx(
        "handler-on-generic-element",
        r#"
export const A = ({ go }: { go: () => void }) => <div onClick={go}>x</div>; // want "this `<div>` has no role but acts as a control"
export const B = ({ go }: { go: () => void }) => <div role="button" tabIndex={0} onClick={go} onKeyDown={go}>x</div>;
"#,
    );
}

#[test]
fn label_without_control() {
    example_tsx(
        "label-without-control",
        r#"
export const A = () => <label>Name</label>; // want "this `<label>` is tied to no control"
export const B = () => <label htmlFor="name">Name</label>;
export const C = () => <label>Name <input /></label>;
export const D = () => <label htmlFor="x"></label>; // want "this `<label>` has no text"
"#,
    );
}

#[test]
fn unknown_autocomplete_token() {
    example_tsx(
        "unknown-autocomplete-token",
        r#"
export const A = () => <input autoComplete="mail" />; // want "is not an autocomplete value"
export const B = () => <input autoComplete="shipping postal-code" />;
export const C = () => <input autoComplete="off" />;
"#,
    );
}

#[test]
fn html_without_lang() {
    example_tsx(
        "html-without-lang",
        r#"
export const Page = () => <html><body>x</body></html>; // want "this `<html>` does not state the language"
export const Good = () => <html lang="en"><body>x</body></html>;
"#,
    );
}

#[test]
fn object_without_fallback() {
    example_tsx(
        "object-without-fallback",
        r#"
export const A = () => <object data="/chart.svg" />; // want "this `<object>` has no fallback content"
export const B = () => <object data="/chart.svg">Sales by month</object>;
"#,
    );
}

#[test]
fn video_without_captions() {
    example_tsx(
        "video-without-captions",
        r#"
export const A = () => <video src="/intro.mp4" controls />; // want "this `<video>` has no captions track"
export const B = () => (
  <video src="/intro.mp4" controls>
    <track kind="captions" src="/intro.vtt" />
  </video>
);
export const C = () => <video src="/loop.mp4" autoPlay muted />;
"#,
    );
}

#[test]
fn scope_on_non_header_cell() {
    example_tsx(
        "scope-on-non-header-cell",
        r#"
export const A = () => <td scope="row">x</td>; // want "`scope` has no meaning on `<td>`"
export const B = () => <th scope="col">Name</th>;
"#,
    );
}

#[test]
fn invalid_button_type() {
    example_tsx(
        "invalid-button-type",
        r#"
export const A = () => <button type="text">Go</button>; // want "is not a button type"
export const B = () => <button type="button">Go</button>;
"#,
    );
}

#[test]
fn button_without_type() {
    example_tsx(
        "button-without-type",
        r#"
export const A = ({ go }: { go: () => void }) => <button onClick={go}>Go</button>; // want "this `<button>` has no `type`"
export const B = ({ go }: { go: () => void }) => <button type="button" onClick={go}>Go</button>;
"#,
    );
}

#[test]
fn distracting_element() {
    example_tsx(
        "distracting-element",
        r#"
export const A = () => <marquee>Sale!</marquee>; // want "`<marquee>` moves or flashes its content"
export const B = () => <strong>Sale!</strong>;
"#,
    );
}
