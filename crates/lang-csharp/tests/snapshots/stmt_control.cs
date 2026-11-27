namespace Flow;

class Control
{
    int Run(int[] values, object state)
    {
        int total = 0, count;
        const int Limit = 10;
        for (int i = 0, j = values.Length - 1; i < j; i++, j--)
        {
            if (values[i] < 0) continue;
            else if (values[i] > Limit) break;
            total += values[i];
        }
        foreach (var (key, value) in new Dictionary<string, int>())
        {
            total -= value;
        }
        while (total > 100) total /= 2;
        do { total++; } while (total < 0);
        switch (state)
        {
            case int n when n > 0:
            case long:
                total += 1;
                goto case 2;
            case 2:
                break;
            case null:
                return -1;
            default:
                goto done;
        }
        try
        {
            checked { total *= 2; }
        }
        catch (OverflowException ex) when (ex.Message.Length > 0)
        {
            throw;
        }
        catch
        {
            throw new InvalidOperationException("failed");
        }
        finally
        {
            count = 0;
        }
        lock (this) { total = unchecked(total + 1); }
        using (var stream = new System.IO.MemoryStream())
        using (stream)
        {
            stream.WriteByte(1);
        }
        fixed (int* p = values) { *p = 1; }
        int Local(int x) => x + total;
        static T Pick<T>(T a, T b) where T : IComparable<T> => a.CompareTo(b) > 0 ? a : b;
        [Obsolete] void Marked() { }
    done:
        return Local(count) + Pick(1, 2);
    }

    IEnumerable<int> Numbers()
    {
        yield return 1;
        yield break;
    }
}
