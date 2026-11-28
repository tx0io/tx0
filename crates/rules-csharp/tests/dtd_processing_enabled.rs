mod common;

use common::example;

#[test]
fn dtd_processing_enabled() {
    example(
        "dtd-processing-enabled",
        r#"
using System.Xml;

class Xml
{
    XmlReaderSettings Make()
    {
        var settings = new XmlReaderSettings();
        settings.DtdProcessing = DtdProcessing.Parse; // want "DTD processing is enabled for this XML reader"
        settings.DtdProcessing = DtdProcessing.Prohibit;
        return settings;
    }
}
"#,
    );
}
