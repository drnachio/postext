// An EPUB waiting for a cover keeps its own session. The queue stays
// available for normal editing and for laying out the jacket itself.
import { nativePublish } from './nativeEngine.js';
import type { PublicationJob } from './print.js';
import type { RequestMessage, ResponseMessage } from './protocol.js';

export type PublicationRequest = Extract<RequestMessage, { kind: 'publish' | 'supplyCover' }>;
type Post = (message: ResponseMessage, transfer?: Transferable[]) => void;
const waiting = new Map<number, PublicationJob>();

export async function cancelPublication(id: number): Promise<void> {
  const job = waiting.get(id);
  if (!job) return;
  waiting.delete(id);
  await job.return(undefined);
}

export async function runPublication(msg: PublicationRequest, cancelled: () => boolean, post: Post): Promise<void> {
  const { id } = msg;
  const job = msg.kind === 'publish'
    ? nativePublish(msg.input, cancelled, progress => post({ kind: 'progress', id, progress }), !!msg.prepareCover)
    : waiting.get(id);
  if (!job) return; // A late cover for a cancelled book.
  waiting.delete(id);
  const step = await job.next(msg.kind === 'supplyCover' ? msg.cover : undefined);
  if (cancelled()) {
    if (!step.done) await job.return(undefined);
    post({ kind: 'cancelled', id });
  } else if (!step.done) {
    const preview = step.value;
    waiting.set(id, job);
    try {
      post({ kind: 'coverRequired', id, preview }, preview.document ? [preview.document.tree.buffer as ArrayBuffer] : []);
    } catch (error) {
      await cancelPublication(id);
      throw error;
    }
  } else if (step.value) {
    const reply = step.value;
    const transfer = [reply.bytes.buffer, ...(reply.document ? [reply.document.tree.buffer] : [])] as ArrayBuffer[];
    for (const file of reply.companions ?? []) transfer.push(file.bytes.buffer as ArrayBuffer);
    post({ kind: 'published', id, reply }, transfer);
  }
}
