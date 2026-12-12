mod common;

use common::example;

#[test]
fn struct_tag() {
    example(
        "struct-tag",
        r#"package p

type Config struct {
	Name     string `json:"name,omitempty" yaml:"name"`
	Unquoted string `json:name` // want "this struct tag cannot be read: the value of `json` is not quoted"
	Spaced   string `json: "spaced"` // want "the value of `json` is not quoted"
	NoColon  string `json` // want "the key `json` is not followed by `:`"
	Open     string `json:"open` // want "the value of `json` is not a valid string"
	Twice    string `json:"a" json:"b"` // want "the key `json` twice"
	YAMLTwice string `yaml:"a" yaml:"b"` // want "the key `yaml` twice"
	Flags    string `long:"type" choice:"mem" choice:"none" default:"mem" default:"x"`
	Typo     string `json:"typo,omitempy"` // want "`omitempy` is not a `json` option; did you mean `omitempty`?"
	Space    string `json:"space, omitempty"` // want "the `json` option ` omitempty` contains a space"
	Spaces   string `json:"two words"`
	XMLSpace string `xml:"x "` // want "the `xml` name `x ` starts or ends with a space"
	XMLTypo  string `xml:"y,attribute"` // want "`attribute` is not an `xml` option"
	Other    string `json:",omitzero,inline,format:RFC3339" xml:"z,attr,omitempty"`
	Custom   string `json:",intern" mapstructure:",squash"`
	Escaped  string "json:\"escaped\""
	Empty    string ``
	_        struct{}
	Inner    struct {
		A string `json:"a"`
		B string `json:"a"` // want "the `json` name `a` is used by more than one field"
	}
	First  int `json:"id"`
	Second int `json:"id,omitempty"` // want "the `json` name `id` is used by more than one field"
	hidden int `json:"name"`
	Skip1  int `json:"-"`
	Skip2  int `json:"-"`
	Dash   int `json:"-,"`
	Both, Neither int `json:"both"` // want "the `json` name `both` is used by more than one field"
	Unnamed       int `json:",omitempty"`
}
"#,
    );
}
