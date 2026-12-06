import { useEffect, useState } from "react";
import { share } from "./ipc";

/** Whether this build can send a recipe or collector to the share Worker. */
export function useCanShare(): boolean {
  const [canShare, setCanShare] = useState(false);

  useEffect(() => {
    let current = true;
    share
      .available()
      .then((value) => current && setCanShare(value))
      .catch(() => current && setCanShare(false));
    return () => {
      current = false;
    };
  }, []);

  return canShare;
}
