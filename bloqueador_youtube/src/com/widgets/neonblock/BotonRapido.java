package com.widgets.neonblock;

import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

/** Boton en el panel de ajustes rapidos, para usarlo sin salir de YouTube. */
public class BotonRapido extends TileService {
    @Override
    public void onStartListening() {
        pintar();
    }

    @Override
    public void onClick() {
        Ajustes.activar(this, !Ajustes.activo(this));
        pintar();
    }

    private void pintar() {
        Tile t = getQsTile();
        if (t == null) return;
        t.setState(Ajustes.activo(this) ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
        t.updateTile();
    }
}
