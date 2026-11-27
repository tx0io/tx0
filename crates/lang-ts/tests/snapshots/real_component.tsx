import React, { useEffect, useMemo, useState } from "react";

type Item = { id: number; title: string; done: boolean };

interface Props {
    items: Item[];
    onToggle: (id: number) => void;
    filter?: "all" | "open" | "done";
}

export function TodoList({ items, onToggle, filter = "all" }: Props) {
    const [query, setQuery] = useState("");
    const visible = useMemo(
        () =>
            items
                .filter((item) => filter === "all" || (filter === "done") === item.done)
                .filter((item) => item.title.toLowerCase().includes(query.toLowerCase())),
        [items, filter, query],
    );

    useEffect(() => {
        document.title = `${visible.length} of ${items.length} shown`;
    }, [visible.length, items.length]);

    if (items.length === 0) {
        return <p className="empty">Nothing to do.</p>;
    }

    return (
        <section aria-label="todos">
            <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search" />
            <ul>
                {visible.map((item) => (
                    <li key={item.id} className={item.done ? "done" : undefined}>
                        <label>
                            <input type="checkbox" checked={item.done} onChange={() => onToggle(item.id)} />
                            {item.title}
                        </label>
                    </li>
                ))}
            </ul>
            {visible.length < items.length && <small>{items.length - visible.length} hidden</small>}
        </section>
    );
}

export default React.memo(TodoList);
