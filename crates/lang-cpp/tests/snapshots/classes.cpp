namespace outer::inner {

class LLVM_ABI Base {
 public:
  Base() = default;
  Base(const Base&) = delete;
  Base& operator=(Base&&) noexcept;
  virtual ~Base();
  virtual int run(int) const = 0;
  operator bool() const { return ok_; }
  static Base* create();

 protected:
  int ok_ : 1;
  unsigned : 3;

 private:
  friend class Derived;
  mutable std::mutex mu_;
  int (*callback_)(int) = nullptr;
  int Base::*member_ = nullptr;
};

template <typename T, template <typename> class Policy = DefaultPolicy>
class Derived : public Base, private Policy<T> {
 public:
  template <typename U>
  explicit Derived(U&& u) : Base(), value_(std::forward<U>(u)) {}
  int run(int x) const override { return x + value_; }
  T* operator->() { return &value_; }
  T& operator[](std::size_t i);

 private:
  T value_{};
};

template <typename T, template <typename> class Policy>
T& Derived<T, Policy>::operator[](std::size_t i) {
  return value_;
}

Base::~Base() {}

Base* Base::create() try {
  return new Derived<int>(1);
} catch (...) {
  return nullptr;
}

enum class Color : std::uint8_t { kRed, kGreen = 2, kBlue };
union Value { int i; float f; };
typedef struct { int x; } Plain;
using Callback = void (*)(int, void*);
extern "C" int c_function(void);
extern template class Derived<int>;
template class Derived<long>;
template <> struct Traits<int> { static constexpr bool value = true; };
static_assert(sizeof(Value) == 4, "size");

}  // namespace outer::inner
