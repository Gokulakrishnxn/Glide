// The scrolling list of blocks. It stays pinned to the newest output unless
// the user has scrolled up to read something.
import { useEffect, useRef } from "react";
import { useSession } from "@/state/session";
import { Block } from "./Block";

export function BlockList() {
  const blocks = useSession((s) => s.blocks);
  const preamble = useSession((s) => s.preamble);
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);

  useEffect(() => {
    const el = scroller.current!;
    const onScroll = () => {
      pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
    };
    const ro = new ResizeObserver(() => {
      if (pinned.current) el.scrollTop = el.scrollHeight;
    });
    el.addEventListener("scroll", onScroll, { passive: true });
    ro.observe(content.current!);
    ro.observe(el);
    return () => {
      el.removeEventListener("scroll", onScroll);
      ro.disconnect();
    };
  }, []);

  // A new command always brings the view back to the bottom.
  useEffect(() => {
    pinned.current = true;
    scroller.current!.scrollTop = scroller.current!.scrollHeight;
  }, [blocks.length]);

  return (
    <div ref={scroller} className="g-scroll min-h-0 flex-1 overflow-x-hidden overflow-y-auto">
      <div ref={content} className="flex min-h-full flex-col justify-end">
        {preamble && <Block info={null} />}
        {blocks.map((b) => (
          <Block key={b.id} info={b} />
        ))}
      </div>
    </div>
  );
}
