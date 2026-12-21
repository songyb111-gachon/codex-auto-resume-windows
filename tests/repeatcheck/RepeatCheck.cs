// The fast check's harness (v0.6.28, plans/v0628-fastcheck, stage 1): the host's surfaces made as the host makes them, each
// of their actions repeated N, 2N and 4N times, what the process HOLDS read after each, and whatever grew named.
//
// Compiled by tests/repeatcheck/repeatcheck.py with the host's own sources (src/gui/host.sources) and RepeatActions.cs, and by
// repeatwindow.py with the settings window's and RepeatWindow.cs; never shipped. Each of the two gives RepeatSide: its
// actions, and what only its sources or framework know. Nothing is shown (each of the two files says how).
//
// Three things are said for an action, and repeatcheck.py judges them:
//   numbers  managed bytes after a full collection, GDI and USER objects, kernel handles, GDI+ objects and the bytes the
//            heaps' blocks hold and what the heaps have committed for them. The growth from 2N to 4N counts; an empty loop of the same shape, run first in the same
//            process, says what the readings move by themselves.
//   paths    every collection, array, linked chain and event reachable from the static fields of the sources' own types and
//            from the action's objects, by its path, whose count rose from 2N to 4N. Nobody lists them (RepeatGraph).
//   said     what the surfaces logged: they swallow their own errors into the log, so a line is an action that did not run.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace CodexAutoResume
{
    internal static class RepeatCheck
    {
        [STAThread]
        private static int Main(string[] args)
        {
            try
            {
                var task = RepeatSide.Read(File.ReadAllText(args[0]));
                string action = args[1];
                int? ended = RepeatSide.Elsewhere(args);
                if (ended != null) return ended.Value;
                int times = int.Parse(args[2], CultureInfo.InvariantCulture);
                if (args.Length > 3) Plant(args[3]);
                Console.OutputEncoding = new System.Text.UTF8Encoding(false);
                Console.WriteLine(Json.Write(Check(action, times, task)));
                return 0;
            }
            catch (Exception exc)
            {
                Console.Error.WriteLine(exc.ToString());
                return 3;
            }
        }

        /// A leak planted in a scratch copy of the sources (repeatcheck.py's PLANTS), turned on; the tree itself has none.
        private static void Plant(string name)
        {
            Type plant = typeof(RepeatCheck).Assembly.GetType("CodexAutoResume.RepeatPlant");
            if (plant == null) throw new InvalidOperationException("these sources have no planted leak");
            plant.GetField("On", BindingFlags.Static | BindingFlags.NonPublic).SetValue(null, name);
        }

        private static Dictionary<string, object> Check(string name, int times, Dictionary<string, object> task)
        {
            AppDomain.MonitoringIsEnabled = true;
            // No background collection: its thread, started at the first one it finds worth it, is five handles and 8 KiB that
            // would come in the middle of a count.
            System.Runtime.GCSettings.LatencyMode = System.Runtime.GCLatencyMode.Batch;
            RepeatAction action = RepeatSide.Make(name);
            var empty = new RepeatEmpty();
            // The empty loop first, over the same task and as many times: what the readings move with nothing done.
            RepeatMeasure quiet = RepeatMeasure.Of(empty, times, task, false);
            RepeatMeasure found = RepeatMeasure.Of(action, times, task, true);
            var answer = found.ToJson();
            foreach (KeyValuePair<string, object> more in action.Extra) answer[more.Key] = more.Value;
            if (RepeatGraph.Holders.Count > 0) answer["holders"] = new List<object>(RepeatGraph.Holders);
            answer["action"] = name;
            answer["times"] = (double)times;
            answer["quiet"] = action.Quiet;
            answer["empty"] = quiet.Growth();
            return answer;
        }
    }

    /// One thing repeated.
    internal abstract class RepeatAction
    {
        /// How often each thing the action must do was done: the proof it did its work.
        internal readonly Dictionary<string, int> Calls = new Dictionary<string, int>();
        /// What the sources logged, each line once.
        internal readonly SortedSet<string> Said = new SortedSet<string>(StringComparer.Ordinal);
        /// What else the action measured, for the answer.
        internal readonly Dictionary<string, object> Extra = new Dictionary<string, object>();
        protected Dictionary<string, object> Task;

        /// The window also measures native growth between successive repetitions.
        internal virtual bool SampleHeaps { get { return false; } }

        /// Steady work that changes nothing: it may hand out no memory either, not only keep none.
        internal virtual bool Quiet { get { return false; } }

        internal virtual void Start(Dictionary<string, object> task)
        {
            Task = task;
            Begin();
        }

        internal virtual void Stop() { End(); }
        internal virtual void Repeat(int i) { Once(i); }
        /// Between two repetitions: the harness's own records emptied, so they are no growth of the action's.
        internal virtual void Between() { }
        protected virtual void Begin() { }
        internal abstract void Once(int i);
        /// Before a reading: nothing left half way.
        internal virtual void Settle() { }
        /// Before every reading, the first of a stretch too: what comes and goes with time in the state it has at every other.
        internal virtual void Ready() { }
        protected virtual void End() { }

        protected void Log(string line) { Said.Add(line); }

        /// CAR_REPEAT_SAY: each thing done is said as it is done.
        private static readonly bool Says = Environment.GetEnvironmentVariable("CAR_REPEAT_SAY") != null;

        protected void Did(string what)
        {
            int count;
            Calls.TryGetValue(what, out count);
            Calls[what] = count + 1;
            if (Says) Console.Error.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff ", CultureInfo.InvariantCulture) + what);
        }
    }

    /// The order a mixture is done in: the seed CAR_REPEAT_SEED names (or the check's own), said in the answer, gives the same again.
    internal sealed class RepeatOrder
    {
        internal readonly int Seed;
        private readonly Random next;

        internal RepeatOrder()
        {
            if (!int.TryParse(Environment.GetEnvironmentVariable("CAR_REPEAT_SEED"), NumberStyles.None, CultureInfo.InvariantCulture, out Seed))
                Seed = 20261219;
            next = new Random(Seed);
        }

        /// 0 to `count` - 1, each once, in another order each time.
        internal int[] Of(int count)
        {
            var order = new int[count];
            for (int at = 0; at < count; at++)
            {
                int other = next.Next(at + 1);
                order[at] = order[other];
                order[other] = at;
            }
            return order;
        }
    }

    /// The empty loop: the same harness round nothing.
    internal sealed class RepeatEmpty : RepeatAction
    {
        internal override void Once(int i) { }
    }

    /// One reading of what the process holds.
    internal sealed class RepeatReading
    {
        internal static readonly string[] Names = { "managed", "gdi", "user", "handles", "gdiplus", "heap", "heaps", "given", "private", "committed" };
        internal readonly long[] Values = new long[Names.Length];

        [StructLayout(LayoutKind.Sequential)]
        private struct HEAP_SUMMARY
        {
            internal uint Cb;
            internal UIntPtr Allocated, Committed, Reserved, MaxReserve;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct MEMORY_COUNTERS
        {
            internal uint Cb, PageFaults;
            internal UIntPtr PeakWorking, Working, PeakPaged, Paged, PeakNonPaged, NonPaged, Pagefile, PeakPagefile, Private;
        }

        [DllImport("gdi32.dll")] private static extern bool GdiFlush();
        [DllImport("user32.dll")] private static extern uint GetGuiResources(IntPtr process, uint flags);
        [DllImport("kernel32.dll")] private static extern IntPtr GetCurrentProcess();
        [DllImport("kernel32.dll")] private static extern IntPtr GetProcessHeap();
        [DllImport("kernel32.dll")] private static extern uint GetProcessHeaps(uint count, IntPtr[] heaps);
        [DllImport("kernel32.dll")] private static extern bool HeapSummary(IntPtr heap, uint flags, ref HEAP_SUMMARY summary);
        [DllImport("kernel32.dll")] private static extern bool GetProcessHandleCount(IntPtr process, out uint count);
        [DllImport("kernel32.dll")] private static extern bool K32GetProcessMemoryInfo(IntPtr process, ref MEMORY_COUNTERS counters, uint size);

        private static HEAP_SUMMARY Summary(IntPtr heap)
        {
            var summary = new HEAP_SUMMARY();
            summary.Cb = (uint)Marshal.SizeOf(typeof(HEAP_SUMMARY));
            // Never a silent 0: a heap that cannot be read would be a number that never grows.
            if (!HeapSummary(heap, 0, ref summary)) throw new InvalidOperationException("HeapSummary");
            return summary;
        }

        private static void ReadHeaps(long[] v)
        {
            v[5] = (long)Summary(GetProcessHeap()).Allocated.ToUInt64();
            var heaps = new IntPtr[256];
            uint count = Math.Min(GetProcessHeaps(256, heaps), 256);
            for (int i = 0; i < count; i++)
            {
                HEAP_SUMMARY one = Summary(heaps[i]);
                v[6] += (long)one.Allocated.ToUInt64();
                // What the heaps took of Windows for those blocks: held bytes may stand while this climbs, in pieces.
                v[9] += (long)one.Committed.ToUInt64();
            }
        }

        internal static RepeatReading Now(bool heapsOnly = false)
        {
            // Between endpoints drain finalizers for native resources. Only the endpoints need the full managed census.
            for (int i = 0; i < (heapsOnly ? 1 : 3); i++)
            {
                GC.Collect();
                GC.WaitForPendingFinalizers();
            }
            GdiFlush();
            var found = new RepeatReading();
            long[] v = found.Values;
            if (heapsOnly)
            {
                ReadHeaps(v);
                return found;
            }
            v[0] = GC.GetTotalMemory(true);
            IntPtr self = GetCurrentProcess();
            v[1] = GetGuiResources(self, 0);
            v[2] = GetGuiResources(self, 1);
            uint handles;
            if (!GetProcessHandleCount(self, out handles)) throw new InvalidOperationException("GetProcessHandleCount");
            v[3] = handles;
            v[4] = RepeatSide.GdipObjects;
            ReadHeaps(v);
            v[7] = AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize;
            var counters = new MEMORY_COUNTERS();
            counters.Cb = (uint)Marshal.SizeOf(typeof(MEMORY_COUNTERS));
            if (K32GetProcessMemoryInfo(self, ref counters, counters.Cb)) v[8] = (long)counters.Private.ToUInt64();
            return found;
        }
    }

    /// An action warmed, then repeated N, 2N and 4N times in all, with the readings and the graph after each.
    internal sealed class RepeatMeasure
    {
        // before[i] is read after the last walk and after[i] before the next, so what the walk itself keeps (its counts, the
        // reflection's own tables) is in no growth.
        // Two more, 2N repetitions each as the one judged, only where the first three say something rose: what grows goes on growing, and one
        // late step does not (repeatcheck.py `lasting`).
        private readonly RepeatReading[] before = new RepeatReading[5], after = new RepeatReading[5];
        private readonly RepeatGraph[] graphs = new RepeatGraph[5];
        // One difference per repetition from 2N to 4N. Fixed storage outside the action and the walk.
        private long[] heap, heaps;
        private bool again;
        private RepeatAction action;
        private double seconds;

        internal static RepeatMeasure Of(RepeatAction action, int times, Dictionary<string, object> task, bool more)
        {
            var found = new RepeatMeasure { action = action };
            if (action.SampleHeaps)
            {
                found.heap = new long[2 * times];
                found.heaps = new long[2 * times];
            }
            var clock = System.Diagnostics.Stopwatch.StartNew();
            action.Start(task);
            try
            {
                RepeatGraph.Walk(action);       // the static constructors the walk runs, run before anything is counted
                int done = 0;
                for (int i = 0; i < 3 || (more && i < 5 && (found.again = found.again || found.Rose())); i++)
                {
                    action.Ready();
                    found.before[i] = RepeatReading.Now();
                    int upto = i < 3 ? times << i : times * 2 * i;
                    // Start afresh after each graph walk. Its allocations belong to no repetition.
                    bool sample = found.heap != null && i == 2;
                    RepeatReading last = found.before[i];
                    for (; done < upto; done++)
                    {
                        action.Repeat(done);
                        action.Between();
                        if (!sample && done + 1 < upto) continue;
                        action.Settle();
                        action.Ready();
                        RepeatReading now = RepeatReading.Now(done + 1 < upto);
                        if (sample) found.Difference(done - 2 * times, last, now);
                        last = now;
                    }
                    found.after[i] = last;
                    found.graphs[i] = RepeatGraph.Walk(action);
                }
            }
            finally
            {
                action.Stop();
            }
            found.seconds = clock.Elapsed.TotalSeconds;
            return found;
        }

        private void Difference(int at, RepeatReading last, RepeatReading now)
        {
            heap[at] = now.Values[5] - last.Values[5];
            heaps[at] = now.Values[6] - last.Values[6];
        }

        /// Whether anything rose from 2N to 4N past what CAR_REPEAT_AGAIN says it may (repeatcheck.py `asked_again`: the most of
        /// each number, and the collections whose rise is known); without it, nothing is measured again.
        private bool Rose()
        {
            string told = Environment.GetEnvironmentVariable("CAR_REPEAT_AGAIN");
            if (string.IsNullOrEmpty(told)) return false;
            Dictionary<string, object> most = RepeatSide.Read(told);
            var numbers = (Dictionary<string, object>)most["numbers"];
            var known = (Dictionary<string, object>)most["paths"];
            for (int n = 0; n < RepeatReading.Names.Length; n++)
                if (numbers.ContainsKey(RepeatReading.Names[n]) &&
                    after[2].Values[n] - before[2].Values[n] > Convert.ToInt64(numbers[RepeatReading.Names[n]])) return true;
            foreach (KeyValuePair<string, long> pair in graphs[2].Counts)
            {
                long two;
                graphs[1].Counts.TryGetValue(pair.Key, out two);
                if (pair.Value <= two) continue;
                bool expected = false;
                foreach (KeyValuePair<string, object> one in known)
                    expected |= pair.Value <= Convert.ToInt64(one.Value) && (pair.Key == one.Key || pair.Key.StartsWith(one.Key + "[", StringComparison.Ordinal)
                                                                              || pair.Key.StartsWith(one.Key + " (", StringComparison.Ordinal));
                if (!expected) return true;
            }
            return false;
        }

        /// The two longer stretches: each number's growth over each, and the counts after each of what rose before.
        private Dictionary<string, object> Again(List<object> rising)
        {
            var growth = new Dictionary<string, object>();
            for (int n = 0; n < RepeatReading.Names.Length; n++)
                growth[RepeatReading.Names[n]] = new List<object> { (double)(after[3].Values[n] - before[3].Values[n]),
                                                                    (double)(after[4].Values[n] - before[4].Values[n]) };
            var counts = new Dictionary<string, object>();
            foreach (object one in rising)
            {
                var path = (string)((Dictionary<string, object>)one)["path"];
                long first, second;
                graphs[3].Counts.TryGetValue(path, out first);
                graphs[4].Counts.TryGetValue(path, out second);
                counts[path] = new List<object> { (double)first, (double)second };
            }
            return new Dictionary<string, object> { { "growth", growth }, { "counts", counts } };
        }

        internal Dictionary<string, object> Growth()
        {
            var found = new Dictionary<string, object>();
            for (int n = 0; n < RepeatReading.Names.Length; n++)
                found[RepeatReading.Names[n]] = new List<object> { (double)(after[1].Values[n] - before[1].Values[n]),
                                                                   (double)(after[2].Values[n] - before[2].Values[n]) };
            return found;
        }

        internal Dictionary<string, object> ToJson()
        {
            var at = new Dictionary<string, object>();
            for (int n = 0; n < RepeatReading.Names.Length; n++)
                at[RepeatReading.Names[n]] = new List<object> { (double)after[0].Values[n], (double)after[1].Values[n],
                                                                (double)after[2].Values[n] };
            var rising = new List<object>();
            foreach (KeyValuePair<string, long> pair in graphs[2].Counts)
            {
                long one, two;
                graphs[0].Counts.TryGetValue(pair.Key, out one);
                graphs[1].Counts.TryGetValue(pair.Key, out two);
                if (pair.Value > two)
                    rising.Add(new Dictionary<string, object> { { "path", pair.Key }, { "n", (double)one }, { "2n", (double)two },
                                                                { "4n", (double)pair.Value } });
            }
            var limits = new List<object>();
            foreach (RepeatGraph graph in graphs) if (graph != null && graph.Limit != null && !limits.Contains(graph.Limit)) limits.Add(graph.Limit);
            var calls = new Dictionary<string, object>();
            foreach (KeyValuePair<string, int> pair in action.Calls) calls[pair.Key] = (double)pair.Value;
            var told = new Dictionary<string, object>
            {
                { "at", at }, { "growth", Growth() }, { "rising", rising }, { "limits", limits },
                { "objects", (double)graphs[2].Objects }, { "paths", (double)graphs[2].Counts.Count },
                { "unfollowed", new List<object>(graphs[2].Unfollowed) }, { "calls", calls },
                { "said", new List<object>(action.Said) }, { "seconds", seconds },
            };
            if (heap != null)
            {
                var process = new List<object>();
                var all = new List<object>();
                foreach (long value in heap) process.Add((double)value);
                foreach (long value in heaps) all.Add((double)value);
                told["native"] = new Dictionary<string, object> { { "heap", process }, { "heaps", all } };
            }
            if (again) told["again"] = Again(rising);
            return told;
        }
    }

    /// The object graph from the static fields of every type of these sources and from the action, as path -> count for each
    /// collection, array, linked chain, event (its handlers), text builder and stream met, whatever its name.
    ///
    /// A path names fields, with "[]" for what a collection holds, so a collection in each of many objects is one path and
    /// its counts are summed. A field that leads from an object to another of the same type (a linked chain) stays on one
    /// path, "(chain)", counting its links. An object is met once, on the shortest path to it. The framework's own objects
    /// are followed only where they hold what was put in them (collections, delegates, pairs, tuples, lazies); any other is
    /// named in Unfollowed, never dropped in silence. A depth or size over the limits is said in Limit, and fails the check.
    internal sealed class RepeatGraph
    {
        internal const int MostDepth = 60, MostObjects = 3000000;
        private const BindingFlags Own = BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic
                                         | BindingFlags.DeclaredOnly;

        internal readonly Dictionary<string, long> Counts = new Dictionary<string, long>(StringComparer.Ordinal);
        internal readonly SortedSet<string> Unfollowed = new SortedSet<string>(StringComparer.Ordinal);
        internal string Limit;
        internal int Objects;
        /// Objects an action wants to know the holder of (something it let go of and found still alive), and the first path
        /// each walk met them on.
        internal static readonly HashSet<object> Sought = new HashSet<object>(new Same());
        internal static readonly SortedSet<string> Holders = new SortedSet<string>(StringComparer.Ordinal);

        private sealed class Same : IEqualityComparer<object>
        {
            bool IEqualityComparer<object>.Equals(object a, object b) { return ReferenceEquals(a, b); }
            int IEqualityComparer<object>.GetHashCode(object value) { return RuntimeHelpers.GetHashCode(value); }
        }

        private sealed class Place
        {
            internal string Name;
            internal int Depth;
            internal long Count = -1, Links;
            internal Place Up;
            internal readonly Dictionary<string, Place> Below = new Dictionary<string, Place>(StringComparer.Ordinal);

            internal Place To(string name)
            {
                Place found;
                if (!Below.TryGetValue(name, out found))
                    found = Below[name] = new Place { Name = name, Depth = Depth + 1, Up = this };
                return found;
            }

            internal void Add(long count) { Count = Math.Max(Count, 0) + count; }

            internal string Path()
            {
                var parts = new List<string>();
                for (Place at = this; at.Up != null; at = at.Up) parts.Add(at.Name);
                parts.Reverse();
                return string.Concat(parts);
            }
        }

        private readonly HashSet<object> seen = new HashSet<object>(new Same());
        private readonly Queue<KeyValuePair<object, Place>> waiting = new Queue<KeyValuePair<object, Place>>();
        private readonly Dictionary<Type, FieldInfo[]> fields = new Dictionary<Type, FieldInfo[]>();
        private readonly Dictionary<Type, bool> plain = new Dictionary<Type, bool>();
        private readonly Place root = new Place { Name = "" };
        private static readonly Assembly Ours = typeof(RepeatGraph).Assembly;

        internal static RepeatGraph Walk(object action)
        {
            var graph = new RepeatGraph();
            graph.Go(action);
            return graph;
        }

        /// The harness's own types: what they hold is the check's, but for the action, whose objects are the surfaces.
        private static bool Harness(Type type)
        {
            for (Type at = type; at != null; at = at.DeclaringType)
                if (at.Name.StartsWith("Repeat", StringComparison.Ordinal)) return true;
            return false;
        }

        private void Go(object action)
        {
            foreach (KeyValuePair<string, object> held in RepeatSide.Roots()) Meet(held.Value, root.To(held.Key));
            foreach (Type type in Ours.GetTypes())
            {
                if (type.ContainsGenericParameters || type.IsEnum || Harness(type)) continue;
                foreach (FieldInfo field in type.GetFields(Own))
                {
                    if (!field.IsStatic || field.IsLiteral || Plain(field.FieldType)) continue;
                    Meet(field.GetValue(null), root.To(Short(type) + "." + Tidy(field.Name)));
                }
            }
            seen.Add(action);
            Fields(action, root.To("action"));
            while (waiting.Count > 0)
            {
                KeyValuePair<object, Place> next = waiting.Dequeue();
                Open(next.Key, next.Value);
                if (Objects > MostObjects)
                {
                    Limit = "more than " + MostObjects + " objects";
                    break;
                }
            }
            Gather(root);
            // Only the counts are kept: nothing the surfaces made is held by the check.
            seen.Clear();
            waiting.Clear();
            root.Below.Clear();
        }

        private void Gather(Place from)
        {
            var left = new Stack<Place>();
            left.Push(from);
            while (left.Count > 0)
            {
                Place at = left.Pop();
                if (at.Count >= 0) Counts[at.Path()] = at.Count;
                if (at.Links > 0) Counts[at.Path() + " (chain)"] = at.Links;
                foreach (Place below in at.Below.Values) left.Push(below);
            }
        }

        private static string Short(Type type)
        {
            return type.DeclaringType != null ? Short(type.DeclaringType) + "." + type.Name : type.Name;
        }

        /// An automatic property's field by the property's name.
        private static string Tidy(string field)
        {
            int end = field.IndexOf(">k__BackingField", StringComparison.Ordinal);
            return end > 0 ? field.Substring(1, end - 1) : field;
        }

        /// Whether a value of this declared type holds nothing to follow: a number, a text, a handle, or a structure of them.
        private bool Plain(Type type)
        {
            if (type.IsPrimitive || type.IsEnum || type.IsPointer || type == typeof(string) || type == typeof(decimal)
                || type == typeof(IntPtr) || type == typeof(UIntPtr)) return true;
            if (!type.IsValueType) return false;
            bool known;
            if (plain.TryGetValue(type, out known)) return known;
            plain[type] = true;
            foreach (FieldInfo field in type.GetFields(Own))
                if (!field.IsStatic && !Plain(field.FieldType))
                {
                    plain[type] = false;
                    break;
                }
            return plain[type];
        }

        /// A value found at `place`: a structure opened where it is, an object met once and opened in its turn.
        private void Meet(object value, Place place)
        {
            if (value == null || Plain(value.GetType())) return;
            if (place.Depth > MostDepth)
            {
                Limit = "deeper than " + MostDepth + ": " + place.Path();
                return;
            }
            if (value.GetType().IsValueType)
            {
                Open(value, place);
                return;
            }
            if (!seen.Add(value)) return;
            Objects++;
            if (Sought.Contains(value)) Holders.Add(place.Path());
            var array = value as Array;
            if (array != null && Plain(value.GetType().GetElementType()))
            {
                place.Add(array.LongLength);
                return;
            }
            waiting.Enqueue(new KeyValuePair<object, Place>(value, place));
        }

        private void Open(object value, Place place)
        {
            Type type = value.GetType();
            var handlers = value as Delegate;
            if (handlers != null)
            {
                Delegate[] list = handlers.GetInvocationList();
                place.Add(list.Length);
                foreach (Delegate one in list) Meet(one.Target, place.To("{handler}"));
                return;
            }
            var array = value as Array;
            if (array != null)
            {
                place.Add(array.LongLength);
                Place held = place.To("[]");
                foreach (object one in array) Meet(one, held);
                return;
            }
            var map = value as IDictionary;
            var several = value as ICollection;
            if (several != null || Counted(type))
            {
                place.Add(several != null ? several.Count : Convert.ToInt64(type.GetProperty("Count").GetValue(value, null)));
                if (map != null)
                    foreach (DictionaryEntry entry in map)
                    {
                        Meet(entry.Key, place.To("[key]"));
                        Meet(entry.Value, place.To("[]"));
                    }
                else
                    foreach (object one in (IEnumerable)value) Meet(one, place.To("[]"));
                // A collection of the sources' own (PlanItem is a Dictionary) has fields of its own too.
                if (type.Assembly == Ours) Fields(value, place);
                return;
            }
            // A framework object the side knows the inside of: a control's children, what listens to it.
            foreach (KeyValuePair<string, object> inside in RepeatSide.Inside(value)) Meet(inside.Value, place.To(inside.Key));
            var text = value as System.Text.StringBuilder;
            if (text != null)
            {
                place.Add(text.Length);
                return;
            }
            var stream = value as Stream;
            if (stream != null && stream.CanSeek)
            {
                place.Add(stream.Length);
                return;
            }
            if (type.Assembly == Ours || (type.Namespace ?? "").StartsWith("System.Collections", StringComparison.Ordinal)
                || (type.IsGenericType && type.Namespace == "System")) Fields(value, place);
            else Unfollowed.Add(type.FullName);
        }

        /// ICollection&lt;T&gt; without ICollection: a HashSet.
        private static bool Counted(Type type)
        {
            foreach (Type one in type.GetInterfaces())
                if (one.IsGenericType && one.GetGenericTypeDefinition() == typeof(ICollection<>)) return type.GetProperty("Count") != null;
            return false;
        }

        private void Fields(object value, Place place)
        {
            Type type = value.GetType();
            FieldInfo[] own;
            if (!fields.TryGetValue(type, out own))
            {
                var found = new List<FieldInfo>();
                for (Type at = type; at != null && at != typeof(object); at = at.BaseType)
                {
                    if (at.Assembly != Ours && type.Assembly == Ours) break;     // the framework's half of a type of ours
                    foreach (FieldInfo field in at.GetFields(Own))
                        if (!field.IsStatic && !Plain(field.FieldType)) found.Add(field);
                }
                own = fields[type] = found.ToArray();
            }
            foreach (FieldInfo field in own)
            {
                object held = field.GetValue(value);
                if (held == null) continue;
                string name = "." + Tidy(field.Name);
                // A chain: the same field of the same type again stays on its path, its links counted.
                if (place.Name == name && held.GetType() == type && !type.IsValueType)
                {
                    if (seen.Contains(held)) continue;
                    place.Links++;
                    Meet(held, place);
                }
                else Meet(held, place.To(name));
            }
        }
    }
}
