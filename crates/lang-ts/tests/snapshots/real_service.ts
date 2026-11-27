import { EventEmitter } from "node:events";
import type { Logger } from "./logger";

export interface CacheOptions<V> {
    readonly ttl: number;
    readonly maxEntries?: number;
    onEvict?(key: string, value: V): void;
}

interface Entry<V> {
    value: V;
    expires: number;
}

/** A small cache with expiry and least-recently-used eviction. */
export class Cache<V> extends EventEmitter {
    private readonly entries = new Map<string, Entry<V>>();
    #hits = 0;
    #misses = 0;

    constructor(private readonly options: CacheOptions<V>, private readonly log?: Logger) {
        super();
    }

    get size(): number {
        return this.entries.size;
    }

    get(key: string, now = Date.now()): V | undefined {
        const entry = this.entries.get(key);
        if (!entry || entry.expires <= now) {
            this.#misses++;
            if (entry) this.evict(key, entry);
            return undefined;
        }
        this.#hits++;
        // Move the entry to the end, so that iteration order is recency order.
        this.entries.delete(key);
        this.entries.set(key, entry);
        return entry.value;
    }

    set(key: string, value: V, now = Date.now()): this {
        this.entries.delete(key);
        this.entries.set(key, { value, expires: now + this.options.ttl });
        const max = this.options.maxEntries ?? Infinity;
        while (this.entries.size > max) {
            const [oldest, entry] = this.entries.entries().next().value as [string, Entry<V>];
            this.evict(oldest, entry);
        }
        return this;
    }

    async getOrLoad(key: string, load: (key: string) => Promise<V>): Promise<V> {
        const cached = this.get(key);
        if (cached !== undefined) {
            return cached;
        }
        try {
            const value = await load(key);
            this.set(key, value);
            return value;
        } catch (error: unknown) {
            this.log?.warn(`loading ${key} failed: ${String(error)}`);
            throw error;
        }
    }

    stats(): { hits: number; misses: number; ratio: number } {
        const total = this.#hits + this.#misses;
        return { hits: this.#hits, misses: this.#misses, ratio: total === 0 ? 0 : this.#hits / total };
    }

    private evict(key: string, entry: Entry<V>): void {
        this.entries.delete(key);
        this.options.onEvict?.(key, entry.value);
        this.emit("evict", key);
    }
}

export function memoize<A extends unknown[], R>(fn: (...args: A) => R, keyOf = (...args: A) => JSON.stringify(args)) {
    const cache = new Cache<R>({ ttl: 60_000 });
    return (...args: A): R => {
        const key = keyOf(...args);
        let value = cache.get(key);
        if (value === undefined) {
            value = fn(...args);
            cache.set(key, value);
        }
        return value;
    };
}

export type Loaded<T> = T extends Cache<infer V> ? V : never;
export const enum State { Idle, Loading, Ready }
