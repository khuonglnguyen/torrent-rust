package org.rustls.platformverifier;

import android.content.Context;
import android.net.http.X509TrustManagerExtensions;

import java.io.ByteArrayInputStream;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.security.cert.CertificateException;
import java.security.cert.CertificateExpiredException;
import java.security.cert.CertificateFactory;
import java.security.cert.CertificateNotYetValidException;
import java.security.cert.X509Certificate;
import java.util.Arrays;
import java.util.Collections;
import java.util.Date;
import java.util.List;

import javax.net.ssl.TrustManager;
import javax.net.ssl.TrustManagerFactory;
import javax.net.ssl.X509TrustManager;

/**
 * Phần Java mà crate rustls-platform-verifier 0.7 gọi qua JNI (tên lớp và chữ ký hàm là cố định).
 * Kiểm tra chuỗi chứng chỉ bằng kho tin cậy của Android; tên miền do rustls tự kiểm tra sau đó.
 * Không kiểm tra thu hồi (OCSP/CRL).
 */
final class CertificateVerifier {
    private static X509TrustManagerExtensions trustManager;

    private CertificateVerifier() {}

    @SuppressWarnings("unused") // Rust gọi
    static VerificationResult verifyCertificateChain(
            Context context,
            String serverName,
            String authType,
            String[] allowedEkus,
            byte[] ocspResponse,
            long nowMillis,
            byte[][] encodedChain) {
        X509Certificate[] chain = new X509Certificate[encodedChain.length];
        try {
            CertificateFactory factory = CertificateFactory.getInstance("X.509");
            for (int i = 0; i < chain.length; i++) {
                chain[i] = (X509Certificate) factory.generateCertificate(new ByteArrayInputStream(encodedChain[i]));
            }
        } catch (CertificateException e) {
            return new VerificationResult(VerificationResult.INVALID_ENCODING, e.toString());
        }

        try {
            chain[0].checkValidity(new Date(nowMillis));
        } catch (CertificateExpiredException | CertificateNotYetValidException e) {
            return new VerificationResult(VerificationResult.EXPIRED, e.toString());
        }

        try {
            // Không có phần mở rộng này nghĩa là chứng chỉ không bị giới hạn mục đích sử dụng.
            List<String> ekus = chain[0].getExtendedKeyUsage();
            if (ekus != null && Collections.disjoint(ekus, Arrays.asList(allowedEkus))) {
                return new VerificationResult(VerificationResult.INVALID_EXTENSION, "EKU: " + ekus);
            }
        } catch (CertificateException e) {
            return new VerificationResult(VerificationResult.INVALID_ENCODING, e.toString());
        }

        X509TrustManagerExtensions trust;
        try {
            trust = systemTrustManager();
        } catch (GeneralSecurityException e) {
            return new VerificationResult(VerificationResult.UNAVAILABLE, e.toString());
        }

        try {
            trust.checkServerTrusted(chain, authType, serverName);
            return new VerificationResult(VerificationResult.OK, null);
        } catch (CertificateException e) {
            return new VerificationResult(VerificationResult.UNKNOWN_CERT, e.toString());
        }
    }

    private static synchronized X509TrustManagerExtensions systemTrustManager() throws GeneralSecurityException {
        if (trustManager == null) {
            TrustManagerFactory factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
            factory.init((KeyStore) null);
            for (TrustManager manager : factory.getTrustManagers()) {
                if (manager instanceof X509TrustManager) {
                    trustManager = new X509TrustManagerExtensions((X509TrustManager) manager);
                    return trustManager;
                }
            }
            throw new GeneralSecurityException("Không có X509TrustManager");
        }
        return trustManager;
    }
}
