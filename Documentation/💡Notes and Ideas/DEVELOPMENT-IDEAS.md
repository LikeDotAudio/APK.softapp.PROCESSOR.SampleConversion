# Development ideas: PROCESSOR.SampleConversion

Ideas visible in the code; not a plan; work lives in the root `roadmap.htm`.

- **One argument builder, two front ends.** The command and the worker share `ffmpeg_args`, so both convert the same way.
- **Contract before transport.** A `schema` number on the answer lets the shape change in the open.
- **The file store as the data path.** Other workers use the same pattern for large data.
- **Bounded work.** A queue of four and a deadline make an overload visible instead of slow.
