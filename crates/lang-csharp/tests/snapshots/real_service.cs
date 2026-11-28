// An order service in the usual style of application code.
#nullable enable
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;

namespace Shop.Orders;

/// <summary>Places and looks up orders.</summary>
public sealed class OrderService : IOrderService, IDisposable
{
    private const int MaxLines = 100;
    private static readonly TimeSpan Timeout = TimeSpan.FromSeconds(30);
    private readonly IOrderRepository _repository;
    private readonly ILogger<OrderService> _logger;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private readonly Dictionary<Guid, Order> _cache = new();
    private bool _disposed;

    public OrderService(IOrderRepository repository, ILogger<OrderService> logger)
    {
        _repository = repository ?? throw new ArgumentNullException(nameof(repository));
        _logger = logger;
    }

    public event EventHandler<OrderPlacedEventArgs>? OrderPlaced;

    public int CachedCount => _cache.Count;

    public decimal this[Guid id] => _cache.TryGetValue(id, out var order) ? order.Total : 0m;

    public async Task<Order> PlaceAsync(Customer customer, IReadOnlyList<OrderLine> lines, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(customer);
        if (lines.Count is 0 or > MaxLines)
        {
            throw new ArgumentException($"An order needs between 1 and {MaxLines} lines, not {lines.Count}.", nameof(lines));
        }

        await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            var total = lines.Sum(line => line.Quantity * line.UnitPrice);
            var discount = customer switch
            {
                { IsPremium: true, Orders: > 10 } => 0.1m,
                { IsPremium: true } => 0.05m,
                _ => 0m,
            };
            var order = new Order(Guid.NewGuid(), customer.Id, lines.ToList(), total * (1 - discount))
            {
                PlacedAt = DateTimeOffset.UtcNow,
            };
            await _repository.SaveAsync(order, cancellationToken);
            _cache[order.Id] = order;
            OrderPlaced?.Invoke(this, new OrderPlacedEventArgs(order));
            _logger.LogInformation("Placed order {OrderId} for {CustomerId}", order.Id, customer.Id);
            return order;
        }
        catch (StorageException ex) when (ex.IsTransient)
        {
            _logger.LogWarning(ex, "Storage is busy, retrying once");
            throw;
        }
        finally
        {
            _gate.Release();
        }
    }

    public IEnumerable<Order> FindLarge(decimal threshold) =>
        from order in _cache.Values
        where order.Total >= threshold
        orderby order.Total descending, order.PlacedAt
        select order;

    public static string Describe(object? value) => value switch
    {
        null => "nothing",
        int n when n < 0 => "negative",
        int[] { Length: 0 } => "empty array",
        [var first, .., var last] => $"from {first} to {last}",
        string { Length: > 3 } s => s[..3] + "...",
        Order(var id, _, _, var total) => $"order {id:N} of {total:C2}",
        _ => value.ToString() ?? string.Empty,
    };

    private static IEnumerable<int> Evens(int limit)
    {
        for (var i = 0; i < limit; i += 2)
        {
            yield return i;
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }
        _disposed = true;
        _gate.Dispose();
        GC.SuppressFinalize(this);
    }
}

public record Order(Guid Id, Guid CustomerId, List<OrderLine> Lines, decimal Total)
{
    public DateTimeOffset PlacedAt { get; init; }
}

public readonly record struct OrderLine(string Sku, int Quantity, decimal UnitPrice);

public interface IOrderService
{
    Task<Order> PlaceAsync(Customer customer, IReadOnlyList<OrderLine> lines, CancellationToken cancellationToken = default);
}

internal enum Status : byte
{
    Open = 1,
    Shipped = 2,
    Cancelled = 4,
}

public class Repository<T>(string connection) where T : class, new()
{
    private readonly string _connection = connection;
    public T Create() => new T();
}
