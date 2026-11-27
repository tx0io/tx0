mod common;

use common::example;

#[test]
fn unhardened_xml_parser() {
    example(
        "unhardened-xml-parser",
        r#"
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;

class Xml {
  DocumentBuilderFactory open() {
    return DocumentBuilderFactory.newInstance(); // want "this `DocumentBuilderFactory` resolves external entities by default"
  }

  DocumentBuilderFactory safe() throws Exception {
    DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
    f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    return f;
  }
}
"#,
    );
}
