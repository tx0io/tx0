mod common;

use common::example;

#[test]
fn argument_exception_name() {
    example(
        "argument-exception-name",
        r#"
using System;

class Orders
{
    void Place(string customer, int quantity)
    {
        if (customer == null)
        {
            throw new ArgumentNullException("customerName"); // want "`customerName` is not a parameter of this method"
        }
        if (quantity < 1)
        {
            throw new ArgumentOutOfRangeException(nameof(quantity));
        }
        throw new ArgumentException("bad order", "order"); // want "`order` is not a parameter of this method"
    }

    int Limit
    {
        set
        {
            if (value < 0) throw new ArgumentOutOfRangeException("value");
        }
    }
}
"#,
    );
}
