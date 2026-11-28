module;
#include <vector>
export module geometry.shapes:circle;
import std;
import <vector>;
export import :point;

export namespace geometry {
inline namespace v1 {

template <typename T>
concept Number = std::integral<T> || std::floating_point<T>;

template <Number T, typename... Rest>
  requires(sizeof...(Rest) < 4)
constexpr auto sum(T first, Rest... rest) noexcept -> T {
  return (first + ... + rest);
}

struct [[nodiscard]] Circle final : Shape {
  using Shape::Shape;
  explicit(false) Circle(double r) : r_{r} {}
  [[nodiscard]] double area() const& override { return 3.14 * r_ * r_; }
  auto operator<=>(const Circle&) const = default;
  friend bool operator==(const Circle&, const Circle&) = default;

 private:
  double r_ = 0.0;
};

}  // namespace v1
}  // namespace geometry

auto generator() -> Task<int> {
  co_yield 1;
  co_await std::suspend_always{};
  co_return 2;
}

void lambdas() {
  auto add = []<typename T>(T a, T b) constexpr { return a + b; };
  auto counter = [n = 0]() mutable { return ++n; };
  auto all = [=, *this, &x, ...pack = std::move(args)] {};
  for (auto&& [key, value] : map) {
    if constexpr (requires { key.size(); }) { use(value); }
  }
  if (auto it = map.find(1); it != map.end()) {}
  switch (int k = f(); k) { case 1: break; }
  using enum Color;
  const char* raw = R"delim(a "raw" )string(  )delim";
  auto len = "text"_len + 12_km + 'c'_ch;
  int big = 1'000'000;
  bool b = a and not c or d;
}
