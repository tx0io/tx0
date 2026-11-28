<!DOCTYPE html>
<html>
<body>
<?php if ($user): ?>
  <p>Hello <?= htmlspecialchars($user->name) ?></p>
<?php elseif ($guest): ?>
  <p>Welcome</p>
<?php else: ?>
  <p>Sign in</p>
<?php endif; ?>
<ul>
<?php foreach ($items as $key => $item): ?>
  <li><?= $key ?>: <?= $item ?></li>
<?php endforeach ?>
</ul>
<?php while ($row = next_row()): echo $row; endwhile; ?>
<?php for ($i = 0; $i < 3; $i++): ?>.<?php endfor; ?>
<?php switch ($mode): ?>
<?php case 'a': ?>A<?php break; ?>
<?php default: ?>D
<?php endswitch; ?>
</body>
</html>
