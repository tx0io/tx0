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
  Object open() throws Exception {
    return DocumentBuilderFactory.newInstance().newDocumentBuilder(); // want "this `DocumentBuilderFactory` resolves external entities by default"
  }

  DocumentBuilderFactory handedOn() {
    return DocumentBuilderFactory.newInstance();
  }

  DocumentBuilderFactory safe() throws Exception {
    DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
    f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    return f;
  }
}

class Shared {
  private final DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance(); // want "this `DocumentBuilderFactory` resolves external entities by default"
}
"#,
    );
}

#[test]
fn unhardened_xml_parser_xml_external_entities() {
    example(
        "unhardened-xml-parser",
        r#"
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.stream.XMLInputFactory;

class Parsers {
  Object open() throws Exception {
    DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance(); // want "this `DocumentBuilderFactory` resolves external entities"
    return factory.newDocumentBuilder();
  }

  Object hardened() throws Exception {
    DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
    factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
    return factory.newDocumentBuilder();
  }

  Object stax() {
    XMLInputFactory inputs = XMLInputFactory.newFactory(); // want "this `XMLInputFactory` resolves"
    return inputs;
  }

  SAXParserFactory handedOn() {
    return SAXParserFactory.newInstance();
  }
}
"#,
    );
}
