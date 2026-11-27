function f<T, U extends T = T, const V extends readonly unknown[] = []>() {}
type Variance<in I, out O, in out B> = (i: I) => O;
let a = f<string>(x);
let b = x < y > z;
let c = x < y;
let d = list<Array<Array<number>>>(y);
let e = a < b, g = c > (d);
let h = f<T>
call();
let i: Array<Array<number>>= [];
let j = x >>> 1, k = y >= 2;
