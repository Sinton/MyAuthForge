import { useEffect, useState } from "react";
import { getProtocolManifest } from "../api/protocolClient";
import { verifyProtocolManifest } from "../api/protocol";

export function useProtocolGuard() {
  const [error, setError] = useState<Error | null>(null);

  useEffect(() => {
    let disposed = false;
    void getProtocolManifest()
      .then((manifest) => verifyProtocolManifest(manifest))
      .catch((reason: unknown) => {
        if (!disposed) setError(reason instanceof Error ? reason : new Error(String(reason)));
      });
    return () => {
      disposed = true;
    };
  }, []);

  return error;
}
