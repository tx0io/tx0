namespace Broken
{
    public class First
    {
        public void Open()
        {
            if (ready)
            {
                Start();
        }

        public void Close()
        {
            Stop();
        }
    }

    public class Second
    {
        public int Value { get; set; }
    }
}
