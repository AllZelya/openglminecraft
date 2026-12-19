using System.Buffers.Binary;
using System.IO.Compression;
using System.Text;

namespace OpenTKMinecracft
{
    // Minimal PNG encoder for screenshots (RGBA, 8 bit, no filtering)
    internal static class PngWriter
    {
        static readonly uint[] CrcTable = BuildCrcTable();

        public static void Save(string path, int width, int height, byte[] rgbaTopDown)
        {
            using var file = File.Create(path);
            file.Write(new byte[] { 137, 80, 78, 71, 13, 10, 26, 10 });

            byte[] header = new byte[13];
            BinaryPrimitives.WriteInt32BigEndian(header.AsSpan(0), width);
            BinaryPrimitives.WriteInt32BigEndian(header.AsSpan(4), height);
            header[8] = 8;  // bit depth
            header[9] = 6;  // RGBA
            WriteChunk(file, "IHDR", header);

            using (var compressed = new MemoryStream())
            {
                using (var zlib = new ZLibStream(compressed, CompressionLevel.Fastest, leaveOpen: true))
                {
                    int stride = width * 4;
                    for (int y = 0; y < height; y++)
                    {
                        zlib.WriteByte(0); // filter: none
                        zlib.Write(rgbaTopDown, y * stride, stride);
                    }
                }
                WriteChunk(file, "IDAT", compressed.ToArray());
            }

            WriteChunk(file, "IEND", Array.Empty<byte>());
        }

        static void WriteChunk(Stream s, string type, byte[] data)
        {
            Span<byte> len = stackalloc byte[4];
            BinaryPrimitives.WriteInt32BigEndian(len, data.Length);
            s.Write(len);

            byte[] typeBytes = Encoding.ASCII.GetBytes(type);
            s.Write(typeBytes);
            s.Write(data);

            uint crc = 0xFFFFFFFF;
            crc = Update(crc, typeBytes);
            crc = Update(crc, data);
            BinaryPrimitives.WriteUInt32BigEndian(len, crc ^ 0xFFFFFFFF);
            s.Write(len);
        }

        static uint Update(uint crc, byte[] data)
        {
            foreach (byte b in data)
                crc = CrcTable[(crc ^ b) & 0xFF] ^ (crc >> 8);
            return crc;
        }

        static uint[] BuildCrcTable()
        {
            var table = new uint[256];
            for (uint n = 0; n < 256; n++)
            {
                uint c = n;
                for (int k = 0; k < 8; k++)
                    c = (c & 1) != 0 ? 0xEDB88320 ^ (c >> 1) : c >> 1;
                table[n] = c;
            }
            return table;
        }
    }
}
