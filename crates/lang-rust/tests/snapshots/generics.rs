fn largest<T: PartialOrd + Copy>(items: &[T]) -> T {
    items[0]
}

fn bounded<'a, 'b: 'a, T, const N: usize>(x: &'a [T; N], y: &'b T) -> impl Iterator<Item = &'a T> + 'a
where
    T: Clone + ?Sized,
    for<'c> &'c T: IntoIterator,
{
    x.iter()
}

struct Buffer<const N: usize = 16, T = u8> {
    data: [T; N],
}

fn nested() -> Vec<Vec<Option<u8>>> {
    Vec::<Vec<Option<u8>>>::new()
}

fn closures<F>(f: F) -> Box<dyn Fn(u8) -> u8 + Send + 'static>
where
    F: FnOnce() -> u8,
{
    Box::new(move |x| x + f())
}

fn qualified<I: Iterator>() -> <I as Iterator>::Item {
    todo!()
}

fn assoc<T: Iterator<Item: Clone>>(t: T) -> usize where T::Item: Default {
    0
}

fn turbofish() {
    let v = "1".parse::<u8>().unwrap();
    let c: Vec<_> = (0..3).collect::<Vec<_>>();
    let s = size_of::<[u8; 4]>();
    let b: Buffer<{ 4 + 4 }> = make::<8>();
    let x: Vec<u8>= Vec::new();
    let n = <Vec<u8> as Default>::default();
}

fn ptrs(f: fn(u8) -> u8, g: unsafe extern "C" fn(*const u8, *mut u8), h: for<'a> fn(&'a u8)) {}

fn precise<'a>(x: &'a u8) -> impl Sized + use<'a> {
    x
}
