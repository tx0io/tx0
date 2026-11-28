mod common;

use common::example;

#[test]
fn volatile_compound() {
    example(
        "volatile-compound",
        r#"
class Stats
{
    private volatile int hits;
    private int misses;

    void Record(bool hit)
    {
        if (hit)
        {
            hits++; // want "updating the volatile field `hits` this way is not atomic"
            this.hits += 2; // want "updating the volatile field `hits` this way is not atomic"
        }
        else
        {
            misses++;
            hits = 0;
        }
    }
}
"#,
    );
}
