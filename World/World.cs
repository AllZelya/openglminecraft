using System.Collections.Concurrent;
using System.Diagnostics;
using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // Keeps the chunks around the player: generates them on worker threads,
    // builds meshes on the main (GL) thread and unloads chunks that are far away.
    internal sealed class World : IDisposable
    {
        public readonly TerrainGenerator Generator;
        public readonly int RenderDistance;

        readonly Dictionary<Vector2i, Chunk> chunks = new();
        readonly Dictionary<Vector2i, Chunk> unloadedModified = new();
        readonly HashSet<Vector2i> pending = new();
        readonly ConcurrentQueue<Chunk> generated = new();
        readonly List<Vector2i> offsets = new();   // sorted by distance from the centre
        readonly int maxPending = Math.Max(2, Environment.ProcessorCount - 1);

        readonly List<float> opaqueBuffer = new();
        readonly List<float> liquidBuffer = new();
        readonly Chunk?[,] neighbourBuffer = new Chunk?[3, 3];
        readonly List<Chunk> liquidSort = new();

        public World(int seed, int renderDistance)
        {
            Generator = new TerrainGenerator(seed);
            RenderDistance = renderDistance;

            int r = renderDistance + 1;
            for (int z = -r; z <= r; z++)
                for (int x = -r; x <= r; x++)
                    if (x * x + z * z <= r * r)
                        offsets.Add(new Vector2i(x, z));
            offsets.Sort((a, b) => (a.X * a.X + a.Y * a.Y).CompareTo(b.X * b.X + b.Y * b.Y));
        }

        public int LoadedChunks => chunks.Count;

        public static Vector2i ChunkCoordOf(Vector3 position)
            => new((int)MathF.Floor(position.X) >> 4, (int)MathF.Floor(position.Z) >> 4);

        // ---------------- block access ----------------

        public BlockType GetBlock(int x, int y, int z)
        {
            if (y < 0 || y >= Chunk.Height)
                return BlockType.Air;
            if (chunks.TryGetValue(new Vector2i(x >> 4, z >> 4), out Chunk? c))
                return c.Get(x & 15, y, z & 15);
            return BlockType.Air;
        }

        public BlockType GetBlock(Vector3i p) => GetBlock(p.X, p.Y, p.Z);

        // unknown (not yet generated) space counts as solid so the player can't fall into it
        public bool IsSolid(int x, int y, int z)
        {
            if (y < 0) return true;
            if (y >= Chunk.Height) return false;
            if (!chunks.TryGetValue(new Vector2i(x >> 4, z >> 4), out Chunk? c))
                return true;
            return Blocks.IsSolid(c.Get(x & 15, y, z & 15));
        }

        public bool SetBlock(Vector3i p, BlockType type)
        {
            if (p.Y < 0 || p.Y >= Chunk.Height)
                return false;
            var coord = new Vector2i(p.X >> 4, p.Z >> 4);
            if (!chunks.TryGetValue(coord, out Chunk? chunk))
                return false;

            int lx = p.X & 15, lz = p.Z & 15;
            chunk.Set(lx, p.Y, lz, type);
            chunk.Modified = true;

            // rebuild this chunk and any neighbour whose faces / shading touch the changed block
            for (int dz = -1; dz <= 1; dz++)
            {
                if (dz == -1 && lz != 0 || dz == 1 && lz != 15) continue;
                for (int dx = -1; dx <= 1; dx++)
                {
                    if (dx == -1 && lx != 0 || dx == 1 && lx != 15) continue;
                    if (chunks.TryGetValue(coord + new Vector2i(dx, dz), out Chunk? c) && HasNeighbours(c.Coord))
                        BuildMesh(c);
                }
            }
            return true;
        }

        // ---------------- streaming ----------------

        public void Update(Vector3 playerPosition)
        {
            Vector2i centre = ChunkCoordOf(playerPosition);

            // 1. collect chunks finished by worker threads
            while (generated.TryDequeue(out Chunk? chunk))
            {
                pending.Remove(chunk.Coord);
                if (ChebyshevDistance(chunk.Coord, centre) > RenderDistance + 3)
                    continue;
                chunks[chunk.Coord] = chunk;
                MarkNeighboursDirty(chunk.Coord);
            }

            // 2. request missing chunks, nearest first
            foreach (Vector2i offset in offsets)
            {
                if (pending.Count >= maxPending)
                    break;
                Vector2i coord = centre + offset;
                if (chunks.ContainsKey(coord) || pending.Contains(coord))
                    continue;

                if (unloadedModified.Remove(coord, out Chunk? saved))
                {
                    saved.Dirty = true;
                    chunks[coord] = saved;
                    MarkNeighboursDirty(coord);
                    continue;
                }

                var chunk = new Chunk(coord);
                pending.Add(coord);
                Task.Run(() =>
                {
                    try
                    {
                        Generator.Generate(chunk);
                    }
                    catch (Exception e)
                    {
                        Console.WriteLine($"Chunk {coord} generation failed: {e}");
                    }
                    generated.Enqueue(chunk);
                });
            }

            // 3. unload far chunks (player-modified ones stay in memory)
            List<Vector2i>? toRemove = null;
            foreach (var (coord, chunk) in chunks)
                if (ChebyshevDistance(coord, centre) > RenderDistance + 3)
                    (toRemove ??= new()).Add(coord);
            if (toRemove != null)
            {
                foreach (Vector2i coord in toRemove)
                {
                    Chunk chunk = chunks[coord];
                    chunk.DisposeMeshes();
                    chunks.Remove(coord);
                    if (chunk.Modified)
                        unloadedModified[coord] = chunk;
                }
            }

            // 4. build meshes for dirty chunks, nearest first, within a time budget
            var timer = Stopwatch.StartNew();
            int r2 = RenderDistance * RenderDistance;
            foreach (Vector2i offset in offsets)
            {
                if (offset.X * offset.X + offset.Y * offset.Y > r2)
                    break;
                Vector2i coord = centre + offset;
                if (!chunks.TryGetValue(coord, out Chunk? chunk) || !chunk.Dirty || !HasNeighbours(coord))
                    continue;
                BuildMesh(chunk);
                if (timer.Elapsed.TotalMilliseconds > 6)
                    break;
            }
        }

        // the chunk under the player and its neighbours are loaded and meshed
        public bool IsReadyAround(Vector3 position)
        {
            Vector2i centre = ChunkCoordOf(position);
            for (int dz = -1; dz <= 1; dz++)
                for (int dx = -1; dx <= 1; dx++)
                    if (!chunks.TryGetValue(centre + new Vector2i(dx, dz), out Chunk? c) || (dx == 0 && dz == 0 && c.Dirty))
                        return false;
            return true;
        }

        static int ChebyshevDistance(Vector2i a, Vector2i b) => Math.Max(Math.Abs(a.X - b.X), Math.Abs(a.Y - b.Y));

        bool HasNeighbours(Vector2i c)
            => chunks.ContainsKey(c + new Vector2i(1, 0)) && chunks.ContainsKey(c + new Vector2i(-1, 0))
            && chunks.ContainsKey(c + new Vector2i(0, 1)) && chunks.ContainsKey(c + new Vector2i(0, -1));

        void MarkNeighboursDirty(Vector2i coord)
        {
            for (int dz = -1; dz <= 1; dz++)
                for (int dx = -1; dx <= 1; dx++)
                    if ((dx != 0 || dz != 0) && chunks.TryGetValue(coord + new Vector2i(dx, dz), out Chunk? c))
                        c.Dirty = true;
        }

        void BuildMesh(Chunk chunk)
        {
            for (int dz = -1; dz <= 1; dz++)
                for (int dx = -1; dx <= 1; dx++)
                {
                    chunks.TryGetValue(chunk.Coord + new Vector2i(dx, dz), out Chunk? c);
                    neighbourBuffer[dx + 1, dz + 1] = c;
                }

            opaqueBuffer.Clear();
            liquidBuffer.Clear();
            ChunkMesher.Build(neighbourBuffer, opaqueBuffer, liquidBuffer);

            chunk.OpaqueMesh ??= new ChunkMesh();
            chunk.OpaqueMesh.Upload(opaqueBuffer);
            chunk.LiquidMesh ??= new ChunkMesh();
            chunk.LiquidMesh.Upload(liquidBuffer);
            chunk.Dirty = false;
        }

        // ---------------- rendering ----------------

        public void RenderOpaque()
        {
            foreach (Chunk chunk in chunks.Values)
                chunk.OpaqueMesh?.Draw();
        }

        // transparent water, far chunks first
        public void RenderLiquid(Vector3 cameraPosition)
        {
            liquidSort.Clear();
            foreach (Chunk chunk in chunks.Values)
                if (chunk.LiquidMesh is { IsEmpty: false })
                    liquidSort.Add(chunk);

            float Dist(Chunk c)
            {
                float dx = c.Coord.X * Chunk.Size + 8 - cameraPosition.X;
                float dz = c.Coord.Y * Chunk.Size + 8 - cameraPosition.Z;
                return dx * dx + dz * dz;
            }
            liquidSort.Sort((a, b) => Dist(b).CompareTo(Dist(a)));

            foreach (Chunk chunk in liquidSort)
                chunk.LiquidMesh!.Draw();
        }

        public void Dispose()
        {
            foreach (Chunk chunk in chunks.Values)
                chunk.DisposeMeshes();
            chunks.Clear();
        }
    }
}
