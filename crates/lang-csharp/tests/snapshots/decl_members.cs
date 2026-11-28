#define TRACE_ON
#region Header
extern alias Legacy;
using System;
#endregion

[assembly: CLSCompliant(false)]

namespace Shapes.Core
{
    public interface IShape<in TContext, out TResult> where TContext : class?, new() where TResult : struct
    {
        static abstract TResult Zero { get; }
        double Area(TContext context);
        event EventHandler Changed;
        int this[int index] { get; }
    }

    [Serializable, Obsolete("use Shape2", error: false)]
    public abstract partial class Shape : IComparable<Shape>, IDisposable
    {
        private protected const double Epsilon = 1e-9;
        protected internal static readonly Shape Empty = null!;
        private volatile int _version;
        private fixed byte _ignored[4];
        private EventHandler? _changed;

        protected Shape() : this(0) { }
        protected Shape(int version) => _version = version;
        ~Shape() { Dispose(); }

        public event EventHandler Changed
        {
            add { _changed += value; }
            remove => _changed -= value;
        }

        public required string Name { get; init; } = "shape";
        public int Version { get => _version; private set { _version = value; } }
        public virtual double this[int corner, bool outer = false] => corner;

        public abstract double Area();
        public int CompareTo(Shape? other) => Area().CompareTo(other?.Area() ?? 0);
        void IDisposable.Dispose() { }
        public void Dispose() => GC.SuppressFinalize(this);

        public static Shape operator +(Shape left, Shape right) => left;
        public static bool operator ==(Shape? a, Shape? b) => ReferenceEquals(a, b);
        public static bool operator !=(Shape? a, Shape? b) => !(a == b);
        public static explicit operator double(Shape s) => s.Area();
        public static implicit operator Shape(double d) => Empty;
        public override bool Equals(object? obj) => obj is Shape s && s == this;
        public override int GetHashCode() => _version;

        public T Convert<T>(Func<Shape, T> converter) where T : notnull
        {
#if TRACE_ON
            Console.WriteLine("traced");
#elif DEBUG
            Console.WriteLine("debug");
#else
            Console.WriteLine("plain");
#endif
#if false
            this is never read { {
#endif
            return converter(this);
        }

        protected delegate void Visitor<T>(ref T shape, out int count, params object[] rest);

        public sealed class Circle(double radius) : Shape
        {
            public override double Area() => Math.PI * radius * radius;
        }
    }

    public readonly ref struct Span2<T>(ref T first)
    {
        private readonly ref T _first = ref first;
    }

    [Flags]
    internal enum Corners : ushort { None = 0, TopLeft = 1 << 0, TopRight = 1 << 1, All = TopLeft | TopRight, }

    public record class Line(Point From, Point To);
    public record struct Point(double X, double Y)
    {
        public readonly double Length => Math.Sqrt(X * X + Y * Y);
    }

    public static class Extensions
    {
        public static bool IsBig(this Shape shape) => shape.Area() > 100;

        extension(Shape shape)
        {
            public bool IsSmall => shape.Area() < 1;
        }
    }
}
