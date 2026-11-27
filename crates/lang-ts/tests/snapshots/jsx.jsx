export function App({ items }) {
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>{item.label}</li>
      ))}
    </ul>
  );
}
const short = <></>;
const comparison = a < b;
const division = <div>{1 / 2}</div>;
