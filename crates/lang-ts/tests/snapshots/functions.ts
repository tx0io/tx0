function plain(a, b) { return a + b; }
function* generator() { yield 1; yield* other(); }
async function asynchronous() { await work(); }
async function* both() { for await (const x of xs) yield x; }
function typed<T>(this: Window, value: T, optional?: string, ...rest: number[]): T { return value; }
function overloaded(x: string): string;
function overloaded(x: number): number;
function overloaded(x: any) { return x; }
export default function () {}
function defaults({ a = 1, b: { c } = {} } = {}, [d, e = 2] = []) {}
