namespace OpenTKMinecracft
{
    internal class Program
    {
        static void Main(string[] args)
        {
            int seed = Environment.TickCount;
            string? screenshotPath = null;

            // optional arguments:
            //   --seed <number>        generate the same world every time
            //   --screenshot <file>    load the world, save a PNG of the first frames and exit
            for (int i = 0; i < args.Length; i++)
            {
                if (args[i] == "--seed" && i + 1 < args.Length && int.TryParse(args[i + 1], out int s))
                {
                    seed = s;
                    i++;
                }
                else if (args[i] == "--screenshot" && i + 1 < args.Length)
                {
                    screenshotPath = args[i + 1];
                    i++;
                }
            }

            Console.WriteLine($"World seed: {seed}");

            using (Game game = new Game(1280, 720, seed, screenshotPath))
            {
                game.Run();
            }
        }
    }
}
