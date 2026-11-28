// Types and values: the table of declared names decides, then the shape.
struct Widget {};
int count = 0;
template <class T> struct Box {};

void declarations_and_expressions(int a, int b, int c, int d) {
  Widget * w;          // a declaration: Widget is a type
  count * a;           // a multiplication: count is a value
  Box<int> box;        // template arguments: Box is a template
  bool x = a < b && c > d;  // comparisons: `&&` between them
  int y = a < b;
  unknown_type * p = nullptr;  // a declaration by shape
  Widget w2();         // the most vexing parse: a function declaration
  Widget w3(Widget()); // also a function declaration
  Widget w4(a, b);     // a variable with arguments
  Widget w5{a};
  std::lock_guard<std::mutex> lock(mutex_);  // a variable: one unknown name in a block
  auto z = std::vector<std::vector<int>>{} ;
  int shifted = a >> 2;
  shifted >>= 1;
  f<int>(a);           // a call with template arguments
  if (a < b || c > d) {}
  (void)static_cast<Box<int>*>(nullptr);
  unsigned(a) < 3u;
}

Widget global(Widget);  // a function declaration outside functions
Widget value(42);       // a variable: the argument is a literal
