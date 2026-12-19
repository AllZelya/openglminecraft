namespace OpenTKMinecracft
{
    // Ken Perlin's improved noise with a seeded permutation table
    internal sealed class Perlin
    {
        readonly int[] p = new int[512];

        public Perlin(int seed)
        {
            var random = new Random(seed);
            int[] perm = Enumerable.Range(0, 256).ToArray();
            for (int i = 255; i > 0; i--)
            {
                int j = random.Next(i + 1);
                (perm[i], perm[j]) = (perm[j], perm[i]);
            }
            for (int i = 0; i < 512; i++)
                p[i] = perm[i & 255];
        }

        static double Fade(double t) => t * t * t * (t * (t * 6 - 15) + 10);
        static double Lerp(double t, double a, double b) => a + t * (b - a);

        static double Grad(int hash, double x, double y, double z)
        {
            int h = hash & 15;
            double u = h < 8 ? x : y;
            double v = h < 4 ? y : (h == 12 || h == 14 ? x : z);
            return ((h & 1) == 0 ? u : -u) + ((h & 2) == 0 ? v : -v);
        }

        // roughly -1..1
        public double Noise(double x, double y, double z)
        {
            int xi = (int)Math.Floor(x), yi = (int)Math.Floor(y), zi = (int)Math.Floor(z);
            x -= xi; y -= yi; z -= zi;
            int X = xi & 255, Y = yi & 255, Z = zi & 255;

            double u = Fade(x), v = Fade(y), w = Fade(z);

            int A = p[X] + Y, AA = p[A] + Z, AB = p[A + 1] + Z;
            int B = p[X + 1] + Y, BA = p[B] + Z, BB = p[B + 1] + Z;

            return Lerp(w,
                Lerp(v, Lerp(u, Grad(p[AA], x, y, z), Grad(p[BA], x - 1, y, z)),
                        Lerp(u, Grad(p[AB], x, y - 1, z), Grad(p[BB], x - 1, y - 1, z))),
                Lerp(v, Lerp(u, Grad(p[AA + 1], x, y, z - 1), Grad(p[BA + 1], x - 1, y, z - 1)),
                        Lerp(u, Grad(p[AB + 1], x, y - 1, z - 1), Grad(p[BB + 1], x - 1, y - 1, z - 1))));
        }

        // fractal brownian motion in 2D, normalised to about -1..1
        public double Fbm(double x, double z, int octaves)
        {
            double sum = 0, amplitude = 1, frequency = 1, norm = 0;
            for (int i = 0; i < octaves; i++)
            {
                sum += Noise(x * frequency, 0.37, z * frequency) * amplitude;
                norm += amplitude;
                amplitude *= 0.5;
                frequency *= 2;
            }
            return sum / norm;
        }
    }
}
