<?php
if ($a) echo 1; elseif ($b) echo 2; else if ($c) echo 3; else echo 4;
while (true) { if ($x) break; else continue 2; }
do { $i--; } while ($i > 0);
for ($i = 0, $j = 10; $i < $j; $i++, $j--) ;
for (;;) { break; }
foreach ($list as &$value) { unset($value); }
foreach ($map as $key => [$x, $y]) {}
switch ($v) {
    case 1;
    case 2:
        echo 'low';
        break;
    default:
        echo 'other';
}
try {
    risky();
} catch (FirstException | \Second\Exception $e) {
    log($e);
} catch (Throwable) {
} finally {
    cleanup();
}
start:
goto start;
declare(ticks=1) { tick(); }
echo 'a', 'b';
return;
__halt_compiler(); raw data ?> <?php not parsed
