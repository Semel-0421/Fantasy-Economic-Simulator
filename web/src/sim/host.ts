import type { WasmSim, WasmSession } from './pkg/fes_wasm.js';
import { runFullscaleBench } from './fullscale_bench';
import type { Request, Response } from './protocol';
import type { GameFiles } from '../data/files';

interface HostResult {
  response: Response;
  transfer: Transferable[];
}
export interface Host {
  handle(request: Request): Promise<HostResult>;
}

function failure({ version, session, id }: Request, error: unknown): Response {
  const reason = error instanceof Error ? error.message : String(error);
  return { version, session, id, ok: false, message: 'The simulation failed: ' + reason, code: 'UNKNOWN' };
}

export function createHost(Session: typeof WasmSession, Sim: typeof WasmSim): Host {
  const session = new Session();
  function dispatch(request: Request): Response {
    if (request.op === 'bench') {
      const { files, expectedHash11 } = request.payload as { files: GameFiles; expectedHash11: string };
      const bench = new Sim(files, 1n);
      try {
        return { version: 1, session: request.session, id: request.id, ok: true, value: runFullscaleBench(bench, expectedHash11) };
      } finally {
        bench.free();
      }
    }
    return JSON.parse(session.dispatch(JSON.stringify(request))) as Response;
  }
  return {
    handle(request) {
      try {
        const response = dispatch(request);
        const transfer: Transferable[] = [];
        if (response.ok && (request.op === 'save' || request.op === 'batch')) {
          const bytes = Uint8Array.from(response.value as number[]);
          response.value = bytes;
          transfer.push(bytes.buffer);
        }
        return Promise.resolve({ response, transfer });
      } catch (error) {
        return Promise.resolve({ response: failure(request, error), transfer: [] });
      }
    },
  };
}

export function serve(ready: Promise<Host>, post: (response: Response, transfer: Transferable[]) => void): (request: Request) => void {
  ready.catch(() => undefined);
  let queue: Promise<void> = Promise.resolve();
  return request => {
    queue = queue.then(async () => {
      const { response, transfer } = await (await ready).handle(request);
      post(response, transfer);
    }).catch((error: unknown) => post(failure(request, error), []));
  };
}
