<?php
declare(strict_types=1);

namespace App\Model;

use App\Contracts\{Arrayable, Jsonable as Json};
use function strlen;
use const PHP_EOL;

#[\Attribute(\Attribute::TARGET_CLASS)]
final readonly class User extends Base implements Arrayable, \Countable
{
    use HasEvents, Loggable {
        HasEvents::log insteadof Loggable;
        Loggable::log as protected writeLog;
    }

    public const string TABLE = 'users';
    private static ?self $instance = null;
    public private(set) int $version = 1;
    public string $label {
        get => strtoupper($this->label);
        set(string $value) { $this->label = trim($value); }
    }

    public function __construct(
        private int $id,
        #[\SensitiveParameter] protected string $secret = '',
        int|string ...$tags,
    ) {}

    abstract protected function list(): static;

    public static function &new(?array $data, A&B $both, (A&B)|null $dnf): never
    {
        throw new \LogicException();
    }
}

interface Shape extends \Countable
{
    const SIDES = 0;
    public function area(): float;
}

trait Greets
{
    public function hello(): string { return 'hi'; }
}

enum Suit: string implements HasLabel
{
    case Hearts = 'H';
    case Spades = 'S';

    public function color(): string
    {
        return match ($this) {
            self::Hearts => 'Red',
            self::Spades => 'Black',
        };
    }
}

function &refs(array &$list, callable $f = null): ?iterable
{
    static $calls = 0, $max;
    global $config;
    return $list;
}

const LIMIT = 10, OTHER = LIMIT * 2;
