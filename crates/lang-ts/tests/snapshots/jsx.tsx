const element = <div className="box" id={id} {...props} data-x="1" aria-label='label'>
  text with spaces, punctuation; and &amp; entities
  {value}
  {/* comment */}
  {...children}
  <Self.Closing prop />
  <svg:circle r="1" />
  <>
    <span>{cond ? <b>yes</b> : <i>no</i>}</span>
  </>
</div>;
const typed = <Select<Option> value={x} />;
const generic = <T,>(value: T) => value;
const nested = <a href={`${base}/path`} onClick={() => go(<b />)}>link</a>;
const attr = <input value=<b /> />;
