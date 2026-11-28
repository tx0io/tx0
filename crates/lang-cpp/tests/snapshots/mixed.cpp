#include <vector>
namespace a::b {
template <typename T, int N = 3>
class Foo : public Bar<T>, private virtual Baz {
public:
  Foo() : x_(0), y_{1} {}
  explicit Foo(int x) noexcept;
  ~Foo() override = default;
  virtual void run() const = 0;
  Foo& operator=(const Foo&) = delete;
  operator bool() const { return x_ > 0; }
  template <class U> U get() const;
  static constexpr int kSize = 4;
private:
  int x_ : 4;
  std::vector<std::vector<int>> y_;
};
template <typename T, int N>
Foo<T, N>::Foo(int x) noexcept : x_(x) {}
}  // namespace a::b
auto f(int a) -> decltype(a) {
  auto [x, y] = std::make_pair(1, 2);
  for (const auto& v : vec) { sum += v; }
  std::vector<int> v{1, 2, 3};
  if (a < b && c > d) return a >> 2;
  auto l = [&, this](int z) mutable -> int { return z * 2; };
  std::unique_ptr<Foo<int>> p = std::make_unique<Foo<int>>(3);
  int* q = static_cast<int*>(nullptr);
  try { throw std::runtime_error("x"); } catch (const std::exception& e) { } catch (...) {}
  return x < y ? x : y;
}
template <class T> concept Hashable = requires(T a) { { std::hash<T>{}(a) } -> std::convertible_to<std::size_t>; };
template <Hashable T> requires std::integral<T> void g(T t) {}
using Vec = std::vector<int>;
extern "C" { int c_func(void); }
int main() { Vec v; v.push_back(R"(raw " string)"); auto s = "abc"_s; co_return; }
