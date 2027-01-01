import type { CoverResolution } from '../../generated/typings';

export type { CoverResolution };

const CoverBridge = {
  getUrl(): string | null {
    return null;
  },

  async getPath(): Promise<string | null> {
    return null;
  },
};

export default CoverBridge;
