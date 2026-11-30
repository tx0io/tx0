#include "absl/base/macros.h"

FMT_BEGIN_NAMESPACE
ABSL_NAMESPACE_BEGIN

FMT_EXPORT template <typename T> class formatter;

class ABSL_MUST_USE_RESULT Status {
 public:
  ABSL_ATTRIBUTE_ALWAYS_INLINE bool ok() const { return true; }
  LLVM_DUMP_METHOD void dump() const;
  int* absl_nonnull data() ABSL_ATTRIBUTE_LIFETIME_BOUND;
  DISALLOW_COPY_AND_ASSIGN(Status);
};

TEST(StatusTest, Ok) {
  EXPECT_TRUE(Status().ok());
  EXPECT_DEATH({ abort(); }, "");
  SCOPE_EXIT { cleanup(); };
  LLVM_DEBUG(dbgs() << "value " << 42 << "\n");
}

BENCHMARK(BM_Format)->Range(8, 512);

#ifdef __cplusplus
extern "C" {
#endif
int c_api(void);
#ifdef __cplusplus
}
#endif

ABSL_NAMESPACE_END

ATTRIBUTE_ALIGNED(64) const juint table[] = { 1, 2 };
struct S_I call_async(struct S_I (*cb)(void)) { return cb(); }
struct S_I value = {};
