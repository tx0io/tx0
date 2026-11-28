mod common;

use common::example;

#[test]
fn numpy_legacy_random() {
    example(
        "numpy-legacy-random",
        r#"
import numpy as np
from numpy.random import randint

np.random.seed(0)  # want "`random.seed` uses NumPy's legacy random state"
state = np.random.RandomState(1)  # want "`random.RandomState` uses NumPy's legacy random state"
value = randint(3)  # want "`random.randint`"
rng = np.random.default_rng(0)
other = rng.integers(3)
"#,
    );
}

#[test]
fn array_from_generator() {
    example(
        "array-from-generator",
        r#"
import numpy

def squares(xs):
    a = numpy.array(x * x for x in xs)  # want "wraps the generator object in a 0-d array"
    b = numpy.asarray((x for x in xs))  # want "`asarray` wraps the generator"
    c = numpy.array([x * x for x in xs])
    d = numpy.fromiter((x for x in xs), dtype=float)
    return a, b, c, d
"#,
    );
}

#[test]
fn where_without_choices() {
    example(
        "where-without-choices",
        r#"
import numpy as np

def pick(a):
    idx = np.where(a > 0)  # want "`where` with only a condition returns indices"
    clipped = np.where(a > 0, a, 0)
    return idx, clipped
"#,
    );
}

#[test]
fn pandas_inplace() {
    example(
        "pandas-inplace",
        r#"
import pandas as pd

def clean(path):
    df = pd.read_csv(path, dtype=str)
    df.dropna(inplace=True)  # want "`inplace=True` makes this call return `None`"
    df.reset_index(drop=True, inplace=False)
    df = df.fillna(0)
    return df
"#,
    );
}

#[test]
fn merge_without_validate() {
    example(
        "merge-without-validate",
        r#"
import pandas as pd

def join(a, b):
    left = pd.merge(a, b, on="id")  # want "does not say which key relationship it expects"
    right = pd.merge(a, b, on="id", validate="one_to_one")
    return left, right
"#,
    );
}

#[test]
fn read_csv_without_dtype() {
    example(
        "read-csv-without-dtype",
        r#"
import pandas as pd

def load(path, opts):
    a = pd.read_csv(path)  # want "`read_csv` guesses the type of every column"
    b = pd.read_table(path, sep=";")  # want "`read_table` guesses"
    c = pd.read_csv(path, dtype={"zip": str})
    d = pd.read_csv(path, **opts)
    return a, b, c, d
"#,
    );
}

#[test]
fn dataframe_values() {
    example(
        "dataframe-values",
        r#"
import pandas as pd

def to_array(df: pd.DataFrame, mapping):
    arr = df.values  # want "`.values` may give a NumPy or an extension array"
    col = df["a"].values  # want "`.values` may give"
    items = mapping.values()
    return arr, col, items, df.to_numpy()
"#,
    );
}

#[test]
fn busday_weekmask_invalid() {
    example(
        "busday-weekmask-invalid",
        r#"
import numpy as np

a = np.busday_count("2024-01-01", "2024-02-01", weekmask="111110")  # want "this week mask is not seven flags"
b = np.is_busday("2024-01-01", "Mon Tue Wednesday")  # want "this week mask"
c = np.busdaycalendar(weekmask=[1, 1, 1, 1, 1, 0])  # want "this week mask"
d = np.busday_count("2024-01-01", "2024-02-01", weekmask="1111100")
e = np.busdaycalendar(weekmask="Mon Tue Wed Thu Fri")
f = np.busday_offset("2024-01-01", 3, "forward", "1111 100")
"#,
    );
}

#[test]
fn recursive_tf_function() {
    example(
        "recursive-tf-function",
        r#"
import tensorflow as tf

@tf.function
def countdown(n):
    if n > 0:
        return countdown(n - 1)  # want "this `tf.function` calls itself"
    return n

@tf.function
def total(n):
    return tf.while_loop(lambda i: i > 0, lambda i: i - 1, [n])

def plain(n):
    return plain(n - 1) if n else 0
"#,
    );
}

#[test]
fn variable_in_tf_function() {
    example(
        "variable-in-tf-function",
        r#"
import tensorflow as tf

@tf.function
def step(x):
    v = tf.Variable(1.0)  # want "a `tf.Variable` made here is created again"
    return x * v

class Layer:
    def __init__(self):
        self.v = None

    @tf.function
    def __call__(self, x):
        if self.v is None:
            self.v = tf.Variable(2.0)
        return x * self.v

w = tf.Variable(0.0)
"#,
    );
}

#[test]
fn tf_gather_validate_indices() {
    example(
        "tf-gather-validate-indices",
        r#"
import tensorflow as tf

def pick(params, idx):
    a = tf.gather(params, idx, validate_indices=True)  # want "`validate_indices` is ignored"
    b = tf.gather(params, idx, axis=1)
    return a, b
"#,
    );
}

#[test]
fn print_in_tf_function() {
    example(
        "print-in-tf-function",
        r#"
import tensorflow as tf

@tf.function
def step(x):
    print("tracing", x)  # want "`print` runs only while this `tf.function` is traced"
    tf.print("value", x)
    return x + 1

def eager(x):
    print(x)
"#,
    );
}

#[test]
fn reduction_without_axis() {
    example(
        "reduction-without-axis",
        r#"
import tensorflow as tf

def loss(x):
    a = tf.reduce_mean(x)  # want "without `axis` this reduction collapses every dimension"
    b = tf.math.reduce_sum(x)  # want "without `axis`"
    c = tf.reduce_sum(x, axis=1)
    d = tf.reduce_max(x, 0)
    return a, b, c, d
"#,
    );
}

#[test]
fn pipeline_without_memory() {
    example(
        "pipeline-without-memory",
        r#"
from sklearn.pipeline import Pipeline, make_pipeline

def build(scaler, model, cache):
    a = Pipeline([("scale", scaler), ("model", model)])  # want "caches no fitted transformers"
    b = make_pipeline(scaler, model)  # want "caches no fitted transformers"
    c = Pipeline([("scale", scaler), ("model", model)], memory=cache)
    return a, b, c
"#,
    );
}

#[test]
fn estimator_init_sets_fitted_attribute() {
    example(
        "estimator-init-sets-fitted-attribute",
        r#"
from sklearn.base import BaseEstimator

class Scaler(BaseEstimator):
    def __init__(self, factor=1.0):
        self.factor = factor
        self.mean_ = None  # want "an attribute ending in `_` set in `__init__`"
        self._cache = None

    def fit(self, x):
        self.mean_ = x.mean()
        return self

class Plain:
    def __init__(self):
        self.mean_ = None
"#,
    );
}

#[test]
fn module_init_without_super() {
    example(
        "module-init-without-super",
        r#"
import torch
from torch import nn

class Net(nn.Module):
    def __init__(self):  # want "this `__init__` never calls `super().__init__()`"
        self.fc = nn.Linear(2, 2)

class Good(torch.nn.Module):
    def __init__(self):
        super().__init__()
        self.fc = nn.Linear(2, 2)

class Old(nn.Module):
    def __init__(self):
        nn.Module.__init__(self)

class Other:
    def __init__(self):
        self.x = 1
"#,
    );
}

#[test]
fn torch_autograd_variable() {
    example(
        "torch-autograd-variable",
        r#"
import torch
from torch.autograd import Variable

x = Variable(torch.ones(2))  # want "`Variable` is deprecated"
y = torch.autograd.Variable(torch.ones(2), requires_grad=True)  # want "`Variable` is deprecated"
z = torch.ones(2, requires_grad=True)
"#,
    );
}

#[test]
fn state_loaded_without_mode() {
    example(
        "state-loaded-without-mode",
        r#"
import torch

def predict(model, path, x):
    model.load_state_dict(torch.load(path))  # want "the weights are loaded but neither `eval()` nor `train()`"
    return model(x)

def evaluate(model, path, x):
    model.load_state_dict(torch.load(path))
    model.eval()
    return model(x)

def restore(model, path):
    model.load_state_dict(torch.load(path))
    return model
"#,
    );
}

#[test]
fn dataloader_without_workers() {
    example(
        "dataloader-without-workers",
        r#"
from torch.utils.data import DataLoader

def loaders(train, test):
    a = DataLoader(train, batch_size=32)  # want "loads batches in the main process"
    b = DataLoader(test, batch_size=32, num_workers=4)
    return a, b
"#,
    );
}

#[test]
fn einops_expression_malformed() {
    example(
        "einops-expression-malformed",
        r#"
from einops import rearrange, reduce, repeat

def shapes(x):
    a = rearrange(x, "b c h w -> b (c h w)")
    b = rearrange(x, "b c h w -> b c h")  # want "axis `w` is on the left of the pattern but not on the right"
    c = reduce(x, "b c h w -> b c", "mean")
    d = reduce(x, "b c -> b c d", "mean")  # want "axis `d` is on the right"
    e = repeat(x, "h w -> h w c", c=3)
    f = rearrange(x, "b (c (h w)) -> b c h w")  # want "the pattern nests parentheses"
    g = rearrange(x, "b c b -> b c")  # want "axis `b` appears twice"
    h = rearrange(x, "b c")  # want "exactly one `->`"
    i = rearrange(x, "b ... c -> b c ...")
    return a, b, c, d, e, f, g, h, i
"#,
    );
}

#[test]
fn unseeded_randomness() {
    example(
        "unseeded-randomness",
        r#"
import numpy as np
from sklearn.model_selection import train_test_split

rng = np.random.default_rng()  # want "without a seed this gives different results"
seeded = np.random.default_rng(42)

def split(x, y):
    a = train_test_split(x, y, test_size=0.2)  # want "without a seed"
    b = train_test_split(x, y, random_state=0)
    c = train_test_split(x, y, shuffle=False)
    return a, b, c
"#,
    );
}
