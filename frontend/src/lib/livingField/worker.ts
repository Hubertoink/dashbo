import { createFieldRenderer, type FieldMessage } from './render';

let render: ReturnType<typeof createFieldRenderer>;
self.onmessage = ({ data }: MessageEvent<FieldMessage>) => {
  if ('canvas' in data) {
    render = createFieldRenderer(data.canvas, data.grain);
  } else {
    render(data);
    self.postMessage(true);
  }
};
