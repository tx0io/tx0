-- Queries with joins, grouping, set operations and common table expressions.
WITH recent AS (
    SELECT o.id, o.customer_id, o.total
    FROM orders AS o
    WHERE o.created_at > DATE '2024-01-01' AND o.status IN ('paid', 'shipped')
)
SELECT c.name, COUNT(*) AS n, SUM(r.total) total
FROM customers c
JOIN recent r ON r.customer_id = c.id
LEFT OUTER JOIN regions g USING (region_id)
WHERE c.deleted_at IS NULL
  AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.customer_id = c.id)
  AND c.score BETWEEN 1 AND 10
  AND c.email LIKE '%@example.com' ESCAPE '!'
GROUP BY c.name
HAVING COUNT(*) > 2
ORDER BY n DESC NULLS LAST, c.name
FETCH FIRST 10 ROWS ONLY;

SELECT a FROM t1 UNION ALL SELECT b FROM t2 EXCEPT SELECT c FROM t3;

SELECT CASE WHEN x > 0 THEN 'pos' WHEN x < 0 THEN 'neg' ELSE 'zero' END AS sign,
       CAST(y AS DECIMAL(10, 2)),
       COALESCE(z, 0) + (SELECT MAX(v) FROM w),
       ROW_NUMBER() OVER (PARTITION BY k ORDER BY v DESC) AS rn
FROM t;
