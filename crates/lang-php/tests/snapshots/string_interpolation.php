<?php
$plain = "no interpolation \$here or {here}";
$single = 'single $quoted';
$simple = "Hello $name, item $list[0] and $map[key] and $map[$k] and $list[-1] and $obj->prop!";
$complex = "Total: {$order->total()} for {$items['first'][0]} and ${legacy} and ${expr . 'x'}";
$nested = "outer {$a["inner {$b}"]} done";
$heredoc = <<<EOT
    Name: $name
    Value: {$obj->get('x')}
      Indented line
    EOT;
$nowdoc = <<<'EOT'
Raw $text {$not} interpolated
EOT;
$sql = <<<"SQL"
SELECT * FROM users WHERE id = {$id}
SQL . ' LIMIT 1';
$cmd = `grep $pattern {$file}`;
$empty = <<<EOT
EOT;
